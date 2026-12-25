<?php

declare(strict_types=1);

namespace KayCue\Tests;

use PHPUnit\Framework\Attributes\RequiresOperatingSystemFamily;
use PHPUnit\Framework\TestCase;

/** Runs KayCue in PHP's built-in web server, where the rules for FFI are the same as in PHP-FPM. */
#[RequiresOperatingSystemFamily('Linux')]
final class WebTest extends TestCase
{
    private string $directory;
    /** @var resource|null */
    private $server;
    private int $port;

    protected function setUp(): void
    {
        $this->directory = sys_get_temp_dir() . '/kaycue-web-' . bin2hex(random_bytes(8));
        mkdir($this->directory, 0o700);
        mkdir("{$this->directory}/cache", 0o700);
        $autoload = var_export(dirname(__DIR__) . '/vendor/autoload.php', true);
        file_put_contents("{$this->directory}/index.php", <<<PHP
            <?php
            require {$autoload};
            try {
                \$kaycue = new KayCue\KayCue(['T' => ['columns' => ['tenant' => 'long']]], cacheDir: __DIR__ . '/cache');
                \$user = \$kaycue->forUser(['T' => ['where' => ['tenant' => (int) \$_GET['tenant']]]]);
                echo json_encode(\$user->compile('T', 'postgres')->params);
            } catch (KayCue\ConfigException \$error) {
                echo \$error->getMessage();
            }
            PHP);
    }

    protected function tearDown(): void
    {
        if ($this->server !== null) {
            // The server's own worker processes do not stop with it.
            $pid = proc_get_status($this->server)['pid'];
            $children = explode(' ', trim((string) file_get_contents("/proc/{$pid}/task/{$pid}/children")));
            foreach (array_filter([...$children, $pid]) as $process) {
                posix_kill((int) $process, 15);
            }
            proc_close($this->server);
        }
        array_map(unlink(...), [...glob("{$this->directory}/cache/*") ?: [], "{$this->directory}/index.php"]);
        rmdir("{$this->directory}/cache");
        rmdir($this->directory);
    }

    public function testExplainsThatFfiIsRestricted(): void
    {
        $this->start(['-d', 'ffi.enable=preload']);
        self::assertStringContainsString("'ffi.enable' in php.ini must allow it", $this->get([1])[0]);
    }

    public function testWorksWithPreloadingInParallelProcesses(): void
    {
        $user = posix_getpwuid(posix_geteuid());
        $this->start([
            '-d', 'ffi.enable=preload', '-d', 'opcache.enable=1', '-d', 'opcache.enable_cli=1',
            '-d', 'opcache.preload=' . dirname(__DIR__) . '/preload.php', '-d', 'opcache.preload_user=' . ($user['name'] ?? ''),
        ]);
        $this->assertTenants();
    }

    public function testWorksWithFfiEnabled(): void
    {
        $this->start(['-d', 'ffi.enable=true']);
        $this->assertTenants();
    }

    /** Sends parallel requests of many tenants. The first ones also compete for the empty cache. */
    private function assertTenants(): void
    {
        for ($round = 0; $round < 10; $round++) {
            $tenants = range($round * 20 + 1, $round * 20 + 20);
            self::assertSame(array_map(static fn(int $t): string => "[{$t}]", $tenants), $this->get($tenants));
        }
    }

    /** @param list<string> $options */
    private function start(array $options): void
    {
        $socket = stream_socket_server('tcp://127.0.0.1:0');
        assert($socket !== false);
        $this->port = (int) substr(strrchr((string) stream_socket_get_name($socket, false), ':') ?: '', 1);
        fclose($socket);
        $server = proc_open(
            [PHP_BINARY, ...$options, '-S', "127.0.0.1:{$this->port}", '-t', $this->directory],
            [1 => ['file', '/dev/null', 'w'], 2 => ['file', '/dev/null', 'w']],
            $pipes,
            env_vars: [...getenv(), 'PHP_CLI_SERVER_WORKERS' => '4'],
        );
        assert($server !== false);
        $this->server = $server;
        for ($i = 0; $i < 100; $i++) {
            $connection = @stream_socket_client("tcp://127.0.0.1:{$this->port}", timeout: 1);
            if ($connection !== false) {
                fclose($connection);
                return;
            }
            usleep(50_000);
        }
        self::fail('The web server did not start.');
    }

    /**
     * Sends all requests at the same time.
     *
     * @param list<int> $tenants
     * @return list<string>
     */
    private function get(array $tenants): array
    {
        $connections = [];
        foreach ($tenants as $tenant) {
            $connection = stream_socket_client("tcp://127.0.0.1:{$this->port}", timeout: 10);
            assert($connection !== false);
            fwrite($connection, "GET /?tenant={$tenant} HTTP/1.0\r\n\r\n");
            $connections[] = $connection;
        }
        return array_map(static fn($c): string => explode("\r\n\r\n", (string) stream_get_contents($c), 2)[1] ?? '', $connections);
    }
}
