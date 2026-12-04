<?php

declare(strict_types=1);

namespace Ooxide;

/**
 * Where the ooxide binary is: OOXIDE_BINARY when set, else the one the Composer plugin
 * installed in the package, else `ooxide` on the PATH.
 */
final class Binary
{
    public static function path(): string
    {
        $configured = getenv('OOXIDE_BINARY');
        if (is_string($configured) && $configured !== '') {
            return $configured;
        }
        $bundled = self::bundledPath();

        return is_file($bundled) ? $bundled : 'ooxide';
    }

    /** Where the Composer plugin installs the binary of `$target`. */
    public static function bundledPath(?string $target = null): string
    {
        $windows = $target !== null ? str_contains($target, 'windows') : PHP_OS_FAMILY === 'Windows';

        return dirname(__DIR__).DIRECTORY_SEPARATOR.'bin'.DIRECTORY_SEPARATOR.($windows ? 'ooxide.exe' : 'ooxide');
    }
}
