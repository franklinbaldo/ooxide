<?php

declare(strict_types=1);

namespace Ooxide\Composer;

use Composer\Composer;
use Composer\EventDispatcher\EventSubscriberInterface;
use Composer\IO\IOInterface;
use Composer\Plugin\PluginInterface;
use Composer\Script\Event;
use Composer\Script\ScriptEvents;
use Ooxide\Installer;
use Throwable;

/**
 * Installs the ooxide binary after `composer install` and `composer update`, so the package
 * works with nothing else to set up. A failure is reported, never fatal: the binary can then
 * be installed with `vendor/bin/ooxide-install`, or pointed to with OOXIDE_BINARY.
 */
final class Plugin implements EventSubscriberInterface, PluginInterface
{
    private const PACKAGE = 'mchev/ooxide';

    private Composer $composer;

    private IOInterface $io;

    public function activate(Composer $composer, IOInterface $io): void
    {
        $this->composer = $composer;
        $this->io = $io;
    }

    public function deactivate(Composer $composer, IOInterface $io): void {}

    public function uninstall(Composer $composer, IOInterface $io): void {}

    public static function getSubscribedEvents(): array
    {
        return [
            ScriptEvents::POST_INSTALL_CMD => 'installBinary',
            ScriptEvents::POST_UPDATE_CMD => 'installBinary',
        ];
    }

    public function installBinary(Event $event): void
    {
        if (getenv('OOXIDE_SKIP_DOWNLOAD')) {
            return;
        }
        $package = $this->composer->getRepositoryManager()->getLocalRepository()->findPackage(self::PACKAGE, '*');
        if ($package === null) {
            // Working on ooxide itself: the binary comes from `cargo build`.
            return;
        }
        $version = $package->isDev() ? null : 'v'.ltrim($package->getPrettyVersion(), 'v');

        try {
            $path = (new Installer)->install($version);
            $this->io->write("<info>ooxide:</info> binary ready at {$path}");
        } catch (Throwable $exception) {
            $this->io->writeError("<warning>ooxide: the binary was not installed: {$exception->getMessage()}</warning>");
            $this->io->writeError('<warning>Run vendor/bin/ooxide-install, or set OOXIDE_BINARY.</warning>');
        }
    }
}
