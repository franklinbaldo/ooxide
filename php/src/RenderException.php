<?php

declare(strict_types=1);

namespace Ooxide;

use RuntimeException;

/**
 * A document the engine could not render, or a worker that could not be reached. In strict
 * mode, the diagnostics say what could not be represented faithfully.
 */
final class RenderException extends RuntimeException
{
    /**
     * @param  list<array{level: 'info'|'warning', code: string, message: string}>  $diagnostics
     */
    public function __construct(string $message, private readonly array $diagnostics = [])
    {
        parent::__construct($message);
    }

    /**
     * @return list<array{level: 'info'|'warning', code: string, message: string}>
     */
    public function diagnostics(): array
    {
        return $this->diagnostics;
    }
}
