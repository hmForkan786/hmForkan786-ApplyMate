<!DOCTYPE html>
<html lang="{{ str_replace('_', '-', app()->getLocale()) }}">
    <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <meta name="description" content="ApplyMate — your personal AI job assistant for discovering jobs, tracking applications, and managing your candidate profile.">
        <meta name="csrf-token" content="{{ csrf_token() }}">

        <title>ApplyMate &mdash; Your Personal AI Job Assistant</title>

        <link rel="icon" href="/branding/applymate-favicon.ico" sizes="any">
        <link rel="icon" type="image/png" sizes="32x32" href="/branding/applymate-favicon-32.png">
        <link rel="apple-touch-icon" sizes="180x180" href="/branding/applymate-apple-touch-icon.png">
        <link rel="manifest" href="/branding/manifest.webmanifest">
        <meta name="theme-color" content="#123DB5">
        <meta name="application-name" content="ApplyMate">

        <!-- Fonts are self-hosted by the production build where licensing permits;
             no remote font origin is required for the desktop CSP. -->

        <!-- Styles / Scripts -->
        @if (file_exists(public_path('build/manifest.json')) || file_exists(public_path('hot')))
            @vite(['resources/css/app.css', 'resources/js/app.js'])
        @else
            <style>
                body {
                    font-family: ui-sans-serif, system-ui, sans-serif;
                    background-color: #f8fafc;
                    color: #1e293b;
                    display: flex;
                    min-height: 100vh;
                    align-items: center;
                    justify-content: center;
                    margin: 0;
                    text-align: center;
                }
            </style>
        @endif
    </head>
    <body>
        <div id="app">
            @if (! file_exists(public_path('build/manifest.json')) && ! file_exists(public_path('hot')))
                <p>
                    ApplyMate frontend assets are not built yet.<br>
                    Run <code>npm run dev</code> (development) or <code>npm run build</code> (production).
                </p>
            @endif
        </div>
    </body>
</html>
