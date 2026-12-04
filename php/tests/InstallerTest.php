<?php

declare(strict_types=1);

namespace Ooxide\Tests;

use Ooxide\Installer;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class InstallerTest extends TestCase
{
    private string $release;

    protected function setUp(): void
    {
        $this->release = sys_get_temp_dir().'/ooxide-release-'.bin2hex(random_bytes(4));
        mkdir($this->release);
    }

    protected function tearDown(): void
    {
        foreach (glob($this->release.'/{,.}*', GLOB_BRACE) ?: [] as $file) {
            if (is_file($file)) {
                unlink($file);
            }
        }
        rmdir($this->release);
    }

    public function test_platforms_map_to_release_targets(): void
    {
        $this->assertSame('x86_64-unknown-linux-gnu', Installer::target('Linux', 'x86_64', false));
        $this->assertSame('aarch64-unknown-linux-musl', Installer::target('Linux', 'aarch64', true));
        $this->assertSame('aarch64-apple-darwin', Installer::target('Darwin', 'arm64'));
        $this->assertSame('x86_64-pc-windows-msvc', Installer::target('Windows', 'AMD64'));
        $this->assertSame('ooxide-x86_64-pc-windows-msvc.exe', Installer::asset('x86_64-pc-windows-msvc'));
    }

    public function test_an_unsupported_platform_is_reported(): void
    {
        $this->expectException(RuntimeException::class);

        Installer::target('Linux', 'riscv64');
    }

    public function test_the_binary_is_installed_when_its_checksum_matches(): void
    {
        $target = 'x86_64-unknown-linux-gnu';
        $this->publish($target, 'binary bytes');
        $destination = $this->release.'/installed';

        $path = (new Installer('file://'.$this->release))->install('v1.0.0', $target, $destination);

        $this->assertSame($destination, $path);
        $this->assertSame('binary bytes', file_get_contents($path));
        $this->assertTrue(is_executable($path));
    }

    public function test_a_binary_that_does_not_match_its_checksum_is_refused(): void
    {
        $target = 'x86_64-unknown-linux-gnu';
        $this->publish($target, 'binary bytes');
        file_put_contents($this->release.'/'.Installer::asset($target), 'tampered bytes');
        $destination = $this->release.'/installed';

        try {
            (new Installer('file://'.$this->release))->install('v1.0.0', $target, $destination);
            $this->fail('The tampered binary was installed.');
        } catch (RuntimeException $exception) {
            $this->assertStringContainsString('Checksum mismatch', $exception->getMessage());
        }
        $this->assertFileDoesNotExist($destination);
    }

    private function publish(string $target, string $bytes): void
    {
        $asset = Installer::asset($target);
        file_put_contents($this->release.'/'.$asset, $bytes);
        file_put_contents($this->release.'/SHA256SUMS', hash('sha256', $bytes)."  {$asset}\n");
    }
}
