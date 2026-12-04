<?php

declare(strict_types=1);

namespace Ooxide\Laravel;

use Illuminate\Contracts\View\Factory as ViewFactory;
use Ooxide\Engine;

final readonly class DocxFactory
{
    /**
     * @param  array{base_directory?: string|null, strict?: bool}  $defaults
     */
    public function __construct(
        private Engine $engine,
        private ViewFactory $views,
        private array $defaults = [],
    ) {}

    /**
     * @param  array<string, mixed>  $data
     * @param  array<string, mixed>  $mergeData
     */
    public function view(string $view, array $data = [], array $mergeData = []): PendingDocx
    {
        return $this->html($this->views->make($view, $data, $mergeData)->render());
    }

    public function html(string $html): PendingDocx
    {
        return new PendingDocx($this->engine, $html, options: $this->defaults);
    }

    public function engine(): Engine
    {
        return $this->engine;
    }
}
