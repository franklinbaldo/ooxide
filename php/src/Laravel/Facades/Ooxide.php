<?php

declare(strict_types=1);

namespace Ooxide\Laravel\Facades;

use Illuminate\Support\Facades\Facade;
use Ooxide\Engine;
use Ooxide\Laravel\DocxFactory;
use Ooxide\Laravel\PendingDocx;

/**
 * @method static PendingDocx view(string $view, array $data = [], array $mergeData = [])
 * @method static PendingDocx html(string $html)
 * @method static Engine engine()
 *
 * @see DocxFactory
 */
final class Ooxide extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return DocxFactory::class;
    }
}
