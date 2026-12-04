<?php

declare(strict_types=1);

namespace Ooxide\Laravel;

use Illuminate\Contracts\Support\Responsable;
use Illuminate\Support\Facades\Storage;
use Ooxide\Docx;
use Ooxide\Engine;
use Symfony\Component\HttpFoundation\HeaderUtils;
use Symfony\Component\HttpFoundation\Response;

/**
 * A document about to be rendered. Immutable: every setter returns a copy.
 */
final readonly class PendingDocx implements Responsable
{
    /**
     * @param  array{base_directory?: string|null, resources?: array<string, string>, stylesheets?: list<string>, strict?: bool, title?: string|null}  $options
     */
    public function __construct(
        private Engine $engine,
        private string $html,
        private string $filename = 'document.docx',
        private array $options = [],
    ) {}

    public function name(string $filename): self
    {
        return new self($this->engine, $this->html, $filename, $this->options);
    }

    /**
     * The directory relative `src` and `href` values are read from (default: public_path()).
     */
    public function baseDirectory(?string $directory): self
    {
        return $this->with('base_directory', $directory);
    }

    /**
     * A file the document refers to by `$reference` (an image `src`, a stylesheet `href`).
     */
    public function resource(string $reference, string $contents): self
    {
        return $this->with('resources', [...($this->options['resources'] ?? []), $reference => $contents]);
    }

    /**
     * CSS applied after the document's own stylesheets.
     */
    public function stylesheet(string $css): self
    {
        return $this->with('stylesheets', [...($this->options['stylesheets'] ?? []), $css]);
    }

    /**
     * Fail rather than approximate what Word cannot represent.
     */
    public function strict(bool $strict = true): self
    {
        return $this->with('strict', $strict);
    }

    public function title(string $title): self
    {
        return $this->with('title', $title);
    }

    public function render(): Docx
    {
        return $this->engine->render($this->html, $this->options);
    }

    public function save(string $path): Docx
    {
        return $this->render()->save($path);
    }

    public function store(string $path, ?string $disk = null): Docx
    {
        $docx = $this->render();
        Storage::disk($disk)->put($path, $docx->bytes());

        return $docx;
    }

    public function download(?string $filename = null): Response
    {
        return $this->response(HeaderUtils::DISPOSITION_ATTACHMENT, $filename ?? $this->filename);
    }

    public function inline(?string $filename = null): Response
    {
        return $this->response(HeaderUtils::DISPOSITION_INLINE, $filename ?? $this->filename);
    }

    public function toResponse($request): Response
    {
        return $this->download();
    }

    private function with(string $option, mixed $value): self
    {
        return new self($this->engine, $this->html, $this->filename, [...$this->options, $option => $value]);
    }

    private function response(string $disposition, string $filename): Response
    {
        $fallback = preg_replace('/[^\x20-\x7e]|[\/\\\\%"]/', '_', $filename) ?? 'document.docx';

        return new Response($this->render()->bytes(), 200, [
            'Content-Type' => Docx::MIME_TYPE,
            'Content-Disposition' => HeaderUtils::makeDisposition($disposition, $filename, $fallback),
        ]);
    }
}
