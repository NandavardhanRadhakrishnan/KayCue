<?php

declare(strict_types=1);

namespace KayCue;

/** A column of a query's result. */
final readonly class Column
{
    /** @param string $type `bool`, `long`, `real`, `string`, `datetime`, or `timespan` (a whole number of microseconds) */
    public function __construct(public string $name, public string $type) {}
}
