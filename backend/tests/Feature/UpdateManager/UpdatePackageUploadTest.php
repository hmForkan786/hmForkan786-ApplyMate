<?php

namespace Tests\Feature\UpdateManager;

use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Storage;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;

class UpdatePackageUploadTest extends TestCase
{
    use RefreshDatabase;

    public function test_chunked_upload_assembles_package_and_returns_path_and_sha256(): void
    {
        Storage::fake('local');

        Sanctum::actingAs(User::factory()->create(['is_admin' => false]));
        $this->post('/api/v1/updates/upload-chunk', [
            'upload_id' => 'test-upload-123456',
            'index' => 0,
            'total' => 2,
            'chunk' => UploadedFile::fake()->createWithContent('chunk.zip', 'denied'),
        ])->assertForbidden();

        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $part0 = str_repeat('A', 1500);
        $part1 = str_repeat('B', 700);
        foreach ([0 => $part0, 1 => $part1] as $index => $content) {
            $this->post('/api/v1/updates/upload-chunk', [
                'upload_id' => 'test-upload-123456',
                'index' => $index,
                'total' => 2,
                'chunk' => UploadedFile::fake()->createWithContent('chunk.zip', $content),
            ])->assertOk()->assertJson(['received' => true, 'index' => $index, 'total' => 2]);
        }

        $response = $this->postJson('/api/v1/updates/upload-complete', [
            'upload_id' => 'test-upload-123456',
            'total' => 2,
            'filename' => 'applymate-update.zip',
        ])->assertOk()
            ->assertJsonStructure(['path', 'filename', 'size_bytes', 'sha256'])
            ->assertJson([
                'filename' => 'applymate-update.zip',
                'size_bytes' => 2200,
                'sha256' => hash('sha256', $part0.$part1),
            ]);

        $assembled = 'updates/uploads/'.basename($response->json('path'));
        $this->assertSame(Storage::disk('local')->path($assembled), $response->json('path'));
        Storage::disk('local')->assertExists($assembled);
        $this->assertSame($part0.$part1, Storage::disk('local')->get($assembled));
        Storage::disk('local')->assertMissing('updates/uploads/test-upload-123456/part-000000');
    }

    public function test_upload_complete_rejects_missing_chunks(): void
    {
        Storage::fake('local');
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $this->post('/api/v1/updates/upload-chunk', [
            'upload_id' => 'test-upload-abcdef',
            'index' => 0,
            'total' => 2,
            'chunk' => UploadedFile::fake()->createWithContent('chunk.zip', 'only-part'),
        ])->assertOk();

        $this->postJson('/api/v1/updates/upload-complete', [
            'upload_id' => 'test-upload-abcdef',
            'total' => 2,
        ])->assertStatus(422)
            ->assertJson(['missing_chunks' => [1]]);
    }
}
