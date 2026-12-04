<?php

declare(strict_types=1);

namespace Ooxide\Tests;

use Ooxide\Engine;
use Ooxide\RenderException;
use PHPUnit\Framework\TestCase;
use ZipArchive;

final class EngineTest extends TestCase
{
    public function test_one_worker_renders_several_documents(): void
    {
        $engine = new Engine(binary: $this->binary());

        $first = $engine->render('<h1>Rapport</h1><p>Un</p>');
        $second = $engine->render('<p>Deux</p>');

        $this->assertStringContainsString('Rapport', $this->documentXml($first->bytes()));
        $this->assertStringContainsString('Deux', $this->documentXml($second->bytes()));
        $this->assertArrayHasKey('render_us', $second->timings());
    }

    public function test_a_refused_document_is_an_exception_and_the_worker_goes_on(): void
    {
        $engine = new Engine(binary: $this->binary());

        try {
            $engine->render('<p>x</p>', ['unknown' => true]);
            $this->fail('The render should have been refused.');
        } catch (RenderException $exception) {
            $this->assertStringContainsString('invalid options', $exception->getMessage());
        }

        $this->assertStringContainsString('Encore', $this->documentXml($engine->render('<p>Encore</p>')->bytes()));
    }

    public function test_options_reach_the_engine_and_diagnostics_come_back(): void
    {
        $engine = new Engine(binary: $this->binary());
        $pixel = base64_decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==');

        $docx = $engine->render('<p class="x">Logo <img src="logo.png"> <img src="missing.png"></p>', [
            'resources' => ['logo.png' => $pixel],
            'stylesheets' => ['.x { color: #c2410c }'],
            'title' => 'Rapport',
        ]);

        // The dominant color of the document becomes its default.
        $this->assertStringContainsString('C2410C', $this->documentXml($docx->bytes(), 'word/styles.xml'));
        $this->assertStringContainsString('<dc:title>Rapport</dc:title>', $this->documentXml($docx->bytes(), 'docProps/core.xml'));
        $this->assertSame(['image'], array_column($docx->warnings(), 'code'));

        try {
            $engine->render('<img src="missing.png">', ['strict' => true]);
            $this->fail('Strict mode should refuse a missing image.');
        } catch (RenderException $exception) {
            $this->assertSame('image', $exception->diagnostics()[0]['code']);
        }
    }

    public function test_a_missing_binary_is_reported(): void
    {
        $engine = new Engine(binary: __DIR__.'/does-not-exist');

        $this->expectException(RenderException::class);

        $engine->render('<p>x</p>');
    }

    private function binary(): string
    {
        $binary = (string) getenv('OOXIDE_BINARY');

        if (! is_file($binary)) {
            $this->markTestSkipped('Build the engine first: cargo build --release');
        }

        return $binary;
    }

    private function documentXml(string $bytes, string $part = 'word/document.xml'): string
    {
        $path = tempnam(sys_get_temp_dir(), 'ooxide');
        file_put_contents($path, $bytes);
        $archive = new ZipArchive;
        $archive->open($path);
        $xml = (string) $archive->getFromName($part);
        $archive->close();
        unlink($path);

        return $xml;
    }
}
