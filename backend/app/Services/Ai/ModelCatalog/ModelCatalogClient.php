<?php

namespace App\Services\Ai\ModelCatalog;

use App\Services\Ai\Exceptions\ModelCatalogException;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;

/** Non-inference OpenRouter catalog client. Never sends prompts or keys in output. */
class ModelCatalogClient
{
    public function __construct(
        private readonly string $baseUrl,
        private readonly ?string $apiKey,
        private readonly int $timeout,
        private readonly int $connectTimeout,
    ) {}

    /** @return list<array<string, mixed>> */
    public function models(): array
    {
        $data = $this->get('/models');
        $models = $data['data'] ?? null;
        if (! is_array($models)) {
            throw ModelCatalogException::invalidResponse();
        }

        return array_values(array_filter($models, 'is_array'));
    }

    /** @return array<string, mixed> */
    public function model(string $modelId): array
    {
        $data = $this->get('/model/' . $modelId);
        $model = $data['data'] ?? null;

        return is_array($model) ? $model : [];
    }

    /** @return list<array<string, mixed>> */
    public function endpoints(string $modelId): array
    {
        $data = $this->get('/models/' . $modelId . '/endpoints');
        $endpoints = $data['data']['endpoints'] ?? null;

        return is_array($endpoints) ? array_values(array_filter($endpoints, 'is_array')) : [];
    }

    /** @return array<string, mixed> */
    private function get(string $path): array
    {
        if (! (bool) config('ai_safety.catalog.live_enabled')) {
            throw ModelCatalogException::liveAccessDisabled();
        }

        $request = Http::timeout($this->timeout)->connectTimeout($this->connectTimeout)
            ->acceptJson();
        if ($this->apiKey) {
            $request = $request->withToken($this->apiKey);
        }

        try {
            $response = $request->get(rtrim($this->baseUrl, '/') . $path);
        } catch (ConnectionException) {
            throw ModelCatalogException::unavailable('connection failed');
        }

        if ($response->status() === 404) {
            return [];
        }
        if (! $response->successful()) {
            throw ModelCatalogException::unavailable('HTTP ' . $response->status());
        }

        $data = $response->json();

        return is_array($data) ? $data : [];
    }
}
