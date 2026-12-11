<?php

namespace App\Support;

/**
 * PHP-side graceful self-exit for the packaged Laravel runtime.
 *
 * The helper launches artisan serve with CREATE_NEW_PROCESS_GROUP, so the PHP
 * process is its own console process group leader. PHP 8.4 CLI on Windows
 * provides sapi_windows_generate_ctrl_event() and
 * PHP_WINDOWS_EVENT_CTRL_BREAK (verified on the installed build). Sending
 * CTRL_BREAK to our own group is the documented, supported way for the PHP
 * process to request its own graceful shutdown without any external kill API.
 *
 * The event is scheduled in a shutdown function, after the control response
 * has been generated, and output buffers are flushed first. This prevents a
 * truncated response. No exit()/die() is called in the request path.
 */
class PhpSelfExit
{
    private static bool $scheduled = false;

    public static function schedule(): void
    {
        if (self::$scheduled) {
            return;
        }
        self::$scheduled = true;
        ignore_user_abort(true);
        // Resolve configuration now: shutdown functions may run after the
        // Laravel container has been torn down (e.g. inside PHPUnit).
        $enabled = (bool) config('runtime.self_exit_enabled', true);

        register_shutdown_function(function () use ($enabled): void {
            // Flush everything the control response produced before any exit
            // event is delivered.
            while (ob_get_level() > 0) {
                @ob_end_flush();
            }
            flush();

            if (! $enabled) {
                return; // tests and non-CLI environments never signal anything
            }
            if (PHP_SAPI !== 'cli' && PHP_SAPI !== 'cli-server') {
                return;
            }
            if (! function_exists('sapi_windows_generate_ctrl_event')
                || ! defined('PHP_WINDOWS_EVENT_CTRL_BREAK')) {
                return;
            }
            // Our process is its own group leader; target that group only.
            @sapi_windows_generate_ctrl_event(PHP_WINDOWS_EVENT_CTRL_BREAK, getmypid());
        });
    }
}
