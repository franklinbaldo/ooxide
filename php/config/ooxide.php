<?php

declare(strict_types=1);

return [

    /*
    | The ooxide binary (OOXIDE_BINARY). Without a path, the one on the PATH.
    */
    'binary' => env('OOXIDE_BINARY'),

    /*
    | Seconds to wait for each answer of the worker before it is stopped.
    */
    'timeout' => 30,

    /*
    | Where relative image and stylesheet paths are read from; null for public_path().
    | ooxide never reads outside of it, and never fetches over the network.
    */
    'base_directory' => env('OOXIDE_BASE_DIRECTORY'),

    /*
    | Fail with the diagnostics instead of approximating what Word cannot represent.
    */
    'strict' => env('OOXIDE_STRICT', false),

];
