<?php

return [

    /*
    |--------------------------------------------------------------------------
    | Compiled View Location
    |--------------------------------------------------------------------------
    |
    | In packaged installations VIEW_COMPILED_PATH is set by RuntimeDataPaths
    | so compiled Blade views live under %APPDATA%\ApplyMate\storage.
    |
    */

    'compiled' => env('VIEW_COMPILED_PATH', storage_path('framework/views')),

    'compiled_extension' => env('VIEW_COMPILED_EXTENSION', 'php'),

];
