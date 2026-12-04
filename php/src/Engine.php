<?php

declare(strict_types=1);

namespace Ooxide;

/**
 * Keeps one `ooxide worker` process and sends it documents, so no process starts per
 * document. The process starts on the first render and is restarted if it dies.
 *
 * Protocol (little-endian u32 lengths): request `[options][html]`, response
 * `[status u8][meta JSON][body]`; see crates/ooxide-cli/src/worker.rs.
 */
final class Engine
{
    /** @var resource|null */
    private $process = null;

    /** @var array{0: resource, 1: resource, 2: resource}|array{} */
    private array $pipes = [];

    public function __construct(
        private readonly ?string $binary = null,
        private readonly float $timeout = 30.0,
    ) {}

    /**
     * Options: `base_directory` (relative images and stylesheets are read there, never
     * outside), `resources` (file contents by the `src` or `href` that refers to them),
     * `stylesheets` (CSS applied after the document's own), `strict` (fail when something
     * cannot be represented faithfully) and `title`.
     *
     * @param  array{base_directory?: string|null, resources?: array<string, string>, stylesheets?: list<string>, strict?: bool, title?: string|null}  $options
     */
    public function render(string $html, array $options = []): Docx
    {
        $this->start();

        if (isset($options['resources'])) {
            $options['resources'] = array_map(base64_encode(...), $options['resources']);
        }
        $options = array_filter($options, fn (mixed $value): bool => $value !== null && $value !== []);
        $optionsJson = $options === [] ? '' : json_encode($options, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);

        try {
            $this->write(pack('V', strlen($optionsJson)).$optionsJson.pack('V', strlen($html)).$html);
            $status = ord($this->read(1));
            $meta = json_decode($this->read(unpack('V', $this->read(4))[1]) ?: '{}', true, flags: JSON_THROW_ON_ERROR);
            $body = $this->read(unpack('V', $this->read(4))[1]);
        } catch (RenderException $exception) {
            $this->close();

            throw $exception;
        }

        if ($status !== 0) {
            throw new RenderException($meta['error'] ?? 'The document could not be rendered.', $meta['diagnostics'] ?? []);
        }

        return new Docx($body, $meta['timings'] ?? [], $meta['diagnostics'] ?? []);
    }

    public function close(): void
    {
        foreach ($this->pipes as $pipe) {
            fclose($pipe);
        }
        $this->pipes = [];

        if ($this->process !== null) {
            proc_close($this->process);
            $this->process = null;
        }
    }

    public function __destruct()
    {
        $this->close();
    }

    private function start(): void
    {
        if ($this->process !== null && proc_get_status($this->process)['running']) {
            return;
        }

        $this->close();

        $binary = $this->binary ?? Binary::path();
        if ($binary !== 'ooxide' && ! is_executable($binary)) {
            throw new RenderException("The ooxide binary [{$binary}] does not exist or is not executable: run vendor/bin/ooxide-install.");
        }

        $process = @proc_open(
            [$binary, 'worker'],
            [0 => ['pipe', 'r'], 1 => ['pipe', 'w'], 2 => ['pipe', 'w']],
            $pipes,
        );

        if ($process === false) {
            throw new RenderException("Could not start the ooxide worker [{$binary}].");
        }

        stream_set_blocking($pipes[1], false);
        stream_set_blocking($pipes[2], false);

        $this->process = $process;
        $this->pipes = $pipes;
    }

    private function write(string $bytes): void
    {
        $length = strlen($bytes);

        for ($written = 0; $written < $length; $written += $chunk) {
            $chunk = @fwrite($this->pipes[0], substr($bytes, $written));

            if ($chunk === false || $chunk === 0) {
                throw new RenderException('The ooxide worker stopped: '.$this->errorOutput());
            }
        }

        fflush($this->pipes[0]);
    }

    private function read(int $length): string
    {
        $data = '';
        $deadline = microtime(true) + $this->timeout;

        while (strlen($data) < $length) {
            $remaining = $deadline - microtime(true);

            if ($remaining <= 0) {
                throw new RenderException("The ooxide worker did not answer within {$this->timeout} seconds.");
            }

            $read = [$this->pipes[1]];
            $write = $except = null;
            $seconds = (int) $remaining;

            if (stream_select($read, $write, $except, $seconds, (int) (($remaining - $seconds) * 1_000_000)) === false) {
                throw new RenderException('Could not wait for the ooxide worker.');
            }

            $chunk = fread($this->pipes[1], $length - strlen($data));

            if ($chunk === false || ($chunk === '' && feof($this->pipes[1]))) {
                throw new RenderException('The ooxide worker stopped: '.$this->errorOutput());
            }

            $data .= $chunk;
        }

        return $data;
    }

    private function errorOutput(): string
    {
        $output = isset($this->pipes[2]) ? trim((string) stream_get_contents($this->pipes[2])) : '';

        return $output !== '' ? $output : 'no error output';
    }
}
