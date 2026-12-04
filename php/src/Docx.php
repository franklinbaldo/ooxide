<?php

declare(strict_types=1);

namespace Ooxide;

/**
 * A rendered document, and what the engine could not represent exactly in it.
 */
final readonly class Docx
{
    public const MIME_TYPE = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document';

    /**
     * @param  array{render_us?: int}  $timings
     * @param  list<array{level: 'info'|'warning', code: string, message: string}>  $diagnostics
     */
    public function __construct(
        private string $bytes,
        private array $timings = [],
        private array $diagnostics = [],
    ) {}

    public function bytes(): string
    {
        return $this->bytes;
    }

    /**
     * @return array{render_us?: int}
     */
    public function timings(): array
    {
        return $this->timings;
    }

    /**
     * Approximations (info) and visible differences (warning), once per kind.
     *
     * @return list<array{level: 'info'|'warning', code: string, message: string}>
     */
    public function diagnostics(): array
    {
        return $this->diagnostics;
    }

    /**
     * @return list<array{level: 'info'|'warning', code: string, message: string}>
     */
    public function warnings(): array
    {
        return array_values(array_filter($this->diagnostics, fn (array $diagnostic): bool => $diagnostic['level'] === 'warning'));
    }

    public function save(string $path): self
    {
        if (file_put_contents($path, $this->bytes) === false) {
            throw new RenderException("Could not write [{$path}].");
        }

        return $this;
    }
}
