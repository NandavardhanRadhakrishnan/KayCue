<?php

declare(strict_types=1);

namespace KayCue\Tests;

use KayCue\ConfigException;
use KayCue\Internal\Installer;
use KayCue\Internal\Wasmtime;
use KayCue\KayCue;
use PHPUnit\Framework\Attributes\RequiresOperatingSystemFamily;
use PHPUnit\Framework\TestCase;

final class InstallationTest extends TestCase
{
    private const TABLES = ['T' => ['columns' => ['a' => 'long']]];

    private string $directory;

    protected function setUp(): void
    {
        $this->directory = sys_get_temp_dir() . '/kaycue-test-' . bin2hex(random_bytes(8));
        mkdir($this->directory, 0o700);
    }

    protected function tearDown(): void
    {
        chmod($this->directory, 0o700);
        array_map(unlink(...), $this->files());
        rmdir($this->directory);
    }

    public function testExplainsAMissingLibrary(): void
    {
        $this->assertRejected('kaycue-install', fn() => new KayCue(self::TABLES, library: "{$this->directory}/missing.so"));
        // This would search the system's directories.
        $this->assertRejected('full path', fn() => new KayCue(self::TABLES, library: 'libwasmtime.so'));
        $file = "{$this->directory}/text.so";
        file_put_contents($file, 'This is not a library.');
        $this->assertRejected('cannot load', fn() => new KayCue(self::TABLES, library: $file));
    }

    public function testUsesALibraryAtAnotherPath(): void
    {
        $path = "{$this->directory}/other-name";
        copy(Wasmtime::defaultPath(), $path);
        self::assertSame("SET TIME ZONE 'UTC'", (new KayCue(self::TABLES, library: $path))->sessionSetup('postgres'));
    }

    public function testExplainsAMissingExtension(): void
    {
        $script = 'require $argv[1]; try { new KayCue\KayCue([]); } catch (KayCue\ConfigException $e) { echo $e->getMessage(); }';
        // Without php.ini, a shared FFI extension is not loaded. `ffi.enable=0` turns off one that is built in.
        [$output, $status] = $this->php(['-n', '-d', 'ffi.enable=0', '-r', $script, dirname(__DIR__) . '/vendor/autoload.php']);
        self::assertSame(0, $status, $output);
        self::assertMatchesRegularExpression("/needs PHP's FFI extension|'ffi.enable' in php.ini/", $output);
    }

    #[RequiresOperatingSystemFamily('Linux')]
    public function testCachesTheCompiledCode(): void
    {
        self::assertSame([], $this->files());
        $first = $this->startInNewProcess();
        self::assertCount(1, $this->files());
        $file = $this->files()[0];
        self::assertSame(0o600, fileperms($file) & 0o777);
        $second = $this->startInNewProcess();
        self::assertLessThan($first / 4, $second);

        // Wasmtime rejects a damaged header, for example from another version, and KayCue compiles the file again.
        $code = (string) file_get_contents($file);
        file_put_contents($file, 'x' . substr($code, 1));
        $this->startInNewProcess();
        self::assertSame(strlen($code), strlen((string) file_get_contents($file)));
        self::assertNotSame('x', file_get_contents($file, length: 1));
        self::assertCount(1, $this->files());
    }

    #[RequiresOperatingSystemFamily('Linux')]
    public function testDoesNotRunCodeThatOthersCanChange(): void
    {
        $start = fn() => $this->startInNewProcess();
        $start();
        $file = $this->files()[0];
        foreach ([0o620, 0o602] as $mode) {
            chmod($file, $mode);
            $this->assertRejected('write access', $start);
        }
        chmod($file, 0o600);
        foreach ([0o770, 0o777, 0o1777] as $mode) {
            chmod($this->directory, $mode);
            $this->assertRejected('write access', $start);
        }
        chmod($this->directory, 0o700);
        if (posix_geteuid() === 0) {
            foreach ([$file, $this->directory] as $path) {
                chown($path, 65534);
                $this->assertRejected('must belong to', $start);
                chown($path, 0);
            }
        }

        // It does not follow a link, and replaces it.
        $target = "{$this->directory}/target";
        rename($file, $target);
        symlink($target, $file);
        $start();
        self::assertFalse(is_link($file));

        $this->assertRejected('does not exist', fn() => new KayCue(self::TABLES, cacheDir: "{$this->directory}/missing"));
        $this->assertRejected('does not exist', fn() => new KayCue(self::TABLES, cacheDir: ''));
    }

    public function testInstallsOnlyTheOfficialArchive(): void
    {
        $archive = "{$this->directory}/archive";
        file_put_contents($archive, 'Something else.');
        $target = "{$this->directory}/library.so";
        try {
            Installer::install(Installer::platform(), $archive, $target);
            self::fail('The archive is wrong.');
        } catch (\RuntimeException $error) {
            self::assertStringContainsString('SHA-256', $error->getMessage());
        }
        // It leaves nothing behind.
        self::assertSame([$archive], $this->files());
    }

    /** Returns the time in milliseconds. The compiled code is shared in one process, so this needs a new one. */
    private function startInNewProcess(): float
    {
        $script = <<<'PHP'
            require $argv[1];
            $start = hrtime(true);
            try {
                $kaycue = new KayCue\KayCue(['T' => ['columns' => ['a' => 'long']]], cacheDir: $argv[2]);
                $params = $kaycue->forUser(['T' => ['where' => ['a' => 1]]])->compile('T', 'postgres')->params;
                echo $params === [1] ? (hrtime(true) - $start) / 1e6 : 'wrong';
            } catch (KayCue\ConfigException $error) {
                echo $error->getMessage();
                exit(3);
            }
            PHP;
        [$output, $status] = $this->php(['-r', $script, dirname(__DIR__) . '/vendor/autoload.php', $this->directory]);
        if ($status === 3) {
            throw new ConfigException($output);
        }
        self::assertTrue($status === 0 && is_numeric($output), $output);
        return (float) $output;
    }

    /**
     * @param list<string> $arguments
     * @return array{string, int}
     */
    private function php(array $arguments): array
    {
        $process = proc_open([PHP_BINARY, ...$arguments], [1 => ['pipe', 'w'], 2 => ['redirect', 1]], $pipes);
        assert($process !== false);
        $output = (string) stream_get_contents($pipes[1]);
        return [$output, proc_close($process)];
    }

    /** @return list<string> */
    private function files(): array
    {
        return array_values(array_map(fn(string $name): string => "{$this->directory}/{$name}", array_diff(scandir($this->directory) ?: [], ['.', '..'])));
    }

    /** @param \Closure(): mixed $action */
    private function assertRejected(string $message, \Closure $action): void
    {
        try {
            $action();
        } catch (ConfigException $error) {
            self::assertStringContainsString($message, $error->getMessage());
            return;
        }
        self::fail('KayCue accepted this.');
    }
}
