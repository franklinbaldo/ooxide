<?php

declare(strict_types=1);

namespace Ooxide;

use RuntimeException;

/**
 * Puts the ooxide binary of this platform next to the package: downloaded from the GitHub
 * release of the installed version, checked against the release's SHA256SUMS, then moved
 * into place in one rename so a failed download never leaves a broken binary behind.
 *
 * `OOXIDE_DOWNLOAD_URL` replaces the release base URL (a mirror, or `file://` for servers
 * without access to GitHub).
 */
final class Installer
{
    public const REPOSITORY = 'mchev/ooxide';

    public function __construct(
        private readonly ?string $baseUrl = null,
    ) {}

    /**
     * Installs the binary of `$version` (a tag such as `v0.2.0`, or null for the latest release)
     * and returns its path, by default inside the package. Nothing is downloaded when the
     * binary in place already matches.
     */
    public function install(?string $version = null, ?string $target = null, ?string $path = null): string
    {
        $target ??= self::target();
        $asset = self::asset($target);
        $base = $this->releaseUrl($version);

        $sums = self::parseChecksums($this->get("{$base}/SHA256SUMS"));
        $expected = $sums[$asset] ?? throw new RuntimeException(
            "The ooxide release has no binary for {$target}: build it with `cargo build --release` and set OOXIDE_BINARY.",
        );

        $path ??= Binary::bundledPath($target);
        if (is_file($path) && hash_file('sha256', $path) === $expected) {
            return $path;
        }

        $bytes = $this->get("{$base}/{$asset}");
        $actual = hash('sha256', $bytes);
        if (! hash_equals($expected, $actual)) {
            throw new RuntimeException("Checksum mismatch for {$asset}: expected {$expected}, got {$actual}.");
        }

        $directory = dirname($path);
        if (! is_dir($directory) && ! mkdir($directory, 0755, true) && ! is_dir($directory)) {
            throw new RuntimeException("Could not create {$directory}.");
        }
        $temporary = $path.'.'.bin2hex(random_bytes(4)).'.tmp';
        if (file_put_contents($temporary, $bytes) === false) {
            throw new RuntimeException("Could not write {$temporary}.");
        }
        chmod($temporary, 0755);
        if (! rename($temporary, $path)) {
            @unlink($temporary);
            throw new RuntimeException("Could not move the binary to {$path}.");
        }

        return $path;
    }

    /**
     * The Rust target of a platform (`x86_64-unknown-linux-gnu`), by default the one PHP runs on.
     */
    public static function target(?string $os = null, ?string $machine = null, ?bool $musl = null): string
    {
        $os ??= PHP_OS_FAMILY;
        $architecture = match (strtolower($machine ?? php_uname('m'))) {
            'x86_64', 'amd64', 'x64' => 'x86_64',
            'aarch64', 'arm64', 'armv8', 'armv8l' => 'aarch64',
            default => throw new RuntimeException("ooxide has no binary for the {$machine} architecture."),
        };

        return match ($os) {
            'Linux' => $architecture.'-unknown-linux-'.(($musl ?? self::usesMusl()) ? 'musl' : 'gnu'),
            'Darwin' => $architecture.'-apple-darwin',
            'Windows' => $architecture === 'x86_64'
                ? 'x86_64-pc-windows-msvc'
                : throw new RuntimeException('ooxide has no binary for Windows on ARM.'),
            default => throw new RuntimeException("ooxide has no binary for {$os}."),
        };
    }

    /** The file name of a target's binary in a release. */
    public static function asset(string $target): string
    {
        return 'ooxide-'.$target.(str_contains($target, 'windows') ? '.exe' : '');
    }

    /**
     * `sha256sum` output: one `<hash>  <file>` per line.
     *
     * @return array<string, string>
     */
    public static function parseChecksums(string $contents): array
    {
        $sums = [];
        foreach (preg_split('/\R/', trim($contents)) ?: [] as $line) {
            if (preg_match('/^([0-9a-f]{64})\s+\*?(\S+)$/i', trim($line), $match) === 1) {
                $sums[$match[2]] = strtolower($match[1]);
            }
        }

        return $sums;
    }

    private static function usesMusl(): bool
    {
        if (is_file('/etc/alpine-release')) {
            return true;
        }
        $ldd = @shell_exec('ldd --version 2>&1');

        return is_string($ldd) && stripos($ldd, 'musl') !== false;
    }

    private function releaseUrl(?string $version): string
    {
        $base = rtrim($this->baseUrl ?? (getenv('OOXIDE_DOWNLOAD_URL') ?: ''), '/');
        if ($base !== '') {
            return $base;
        }
        $repository = 'https://github.com/'.self::REPOSITORY.'/releases';

        return $version === null ? "{$repository}/latest/download" : "{$repository}/download/{$version}";
    }

    private function get(string $url): string
    {
        $headers = ['User-Agent: ooxide-installer'];
        $context = stream_context_create([
            'http' => ['header' => $headers, 'follow_location' => 1, 'max_redirects' => 5, 'timeout' => 120],
            'ssl' => ['verify_peer' => true, 'verify_peer_name' => true],
        ]);
        $contents = @file_get_contents($url, false, $context);
        if ($contents === false) {
            $error = error_get_last()['message'] ?? 'not found or unreachable';
            throw new RuntimeException("Could not download {$url}: {$error}");
        }

        return $contents;
    }
}
