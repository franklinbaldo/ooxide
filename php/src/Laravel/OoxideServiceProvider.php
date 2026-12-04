<?php

declare(strict_types=1);

namespace Ooxide\Laravel;

use Illuminate\Support\ServiceProvider;
use Ooxide\Engine;

final class OoxideServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->mergeConfigFrom(__DIR__.'/../../config/ooxide.php', 'ooxide');

        // One engine, so a queue worker or Octane keeps one ooxide process across documents.
        $this->app->singleton(Engine::class, fn ($app): Engine => new Engine(
            binary: $app['config']->get('ooxide.binary'),
            timeout: (float) $app['config']->get('ooxide.timeout', 30),
        ));
        $this->app->singleton(DocxFactory::class, fn ($app): DocxFactory => new DocxFactory(
            $app->make(Engine::class),
            $app->make('view'),
            [
                'base_directory' => $app['config']->get('ooxide.base_directory') ?? $app->publicPath(),
                'strict' => (bool) $app['config']->get('ooxide.strict', false),
            ],
        ));
    }

    public function boot(): void
    {
        $this->publishes([__DIR__.'/../../config/ooxide.php' => config_path('ooxide.php')], 'ooxide-config');
    }
}
