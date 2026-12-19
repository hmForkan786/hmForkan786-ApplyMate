<?php

namespace Tests\Feature\Api\V1;

use Tests\TestCase;

class HealthTest extends TestCase
{
    /**
     * The versioned health endpoint returns the expected payload.
     */
    public function test_health_endpoint_returns_healthy_payload(): void
    {
        $response = $this->getJson('/api/v1/health');

        $response->assertStatus(200)
            ->assertJson([
                'success' => true,
                'app' => 'ApplyMate',
                'version' => '1.0.1',
                'status' => 'healthy',
            ])
            ->assertJsonStructure([
                'success',
                'app',
                'version',
                'status',
                'timestamp',
            ]);
    }

    /**
     * The timestamp is a valid ISO-8601 string.
     */
    public function test_health_endpoint_timestamp_is_iso8601(): void
    {
        $response = $this->getJson('/api/v1/health');

        $response->assertStatus(200);

        $timestamp = $response->json('timestamp');

        $this->assertNotEmpty($timestamp);
        $this->assertIsString($timestamp);
        $this->assertMatchesRegularExpression(
            '/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}/',
            $timestamp
        );
    }
}
