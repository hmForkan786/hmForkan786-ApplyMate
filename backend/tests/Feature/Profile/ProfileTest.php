<?php

namespace Tests\Feature\Profile;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Storage;
use Tests\TestCase;

class ProfileTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function registerAndLogin(): \App\Models\User
    {
        $user = \App\Models\User::factory()->create();
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);

        return $user;
    }

    public function test_profile_requires_authentication(): void
    {
        $this->getJson('/api/v1/profile', self::SPA_HEADERS)->assertStatus(401);
        $this->putJson('/api/v1/profile', [], self::SPA_HEADERS)->assertStatus(401);
        $this->getJson('/api/v1/profile/resumes', self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_profile_show_creates_empty_profile(): void
    {
        $this->registerAndLogin();

        $response = $this->getJson('/api/v1/profile', self::SPA_HEADERS);

        $response->assertStatus(200)
            ->assertJsonPath('skills', [])
            ->assertJsonPath('educations', [])
            ->assertJsonPath('experiences', [])
            ->assertJsonPath('resumes', []);
    }

    public function test_profile_update_persists_personal_info(): void
    {
        $this->registerAndLogin();

        $response = $this->putJson('/api/v1/profile', [
            'name' => 'Updated Name',
            'phone' => '+1 555 0100',
            'location' => 'Remote',
            'country' => 'US',
            'summary' => 'Senior engineer.',
            'skills' => ['PHP', 'Vue'],
        ], self::SPA_HEADERS);

        $response->assertStatus(200)
            ->assertJsonPath('user.name', 'Updated Name')
            ->assertJsonPath('profile.phone', '+1 555 0100')
            ->assertJsonPath('profile.location', 'Remote')
            ->assertJsonPath('profile.country', 'US')
            ->assertJsonPath('profile.summary', 'Senior engineer.')
            ->assertJsonPath('skills', ['PHP', 'Vue']);

        $this->getJson('/api/v1/profile', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('profile.phone', '+1 555 0100')
            ->assertJsonPath('skills', ['PHP', 'Vue']);
    }

    public function test_profile_rejects_duplicate_email(): void
    {
        $other = \App\Models\User::factory()->create(['email' => 'other@example.com']);
        $this->registerAndLogin();

        $this->putJson('/api/v1/profile', [
            'email' => 'other@example.com',
        ], self::SPA_HEADERS)->assertStatus(422)
            ->assertJsonValidationErrors(['email']);
    }

    public function test_education_crud(): void
    {
        $this->registerAndLogin();

        $create = $this->postJson('/api/v1/profile/educations', [
            'institution' => 'ACME University',
            'degree' => 'BSc',
            'field_of_study' => 'Computer Science',
            'start_date' => '2015-09-01',
            'end_date' => '2019-06-01',
        ], self::SPA_HEADERS);

        $create->assertStatus(201);
        $id = $create->json('education.id');

        $this->putJson("/api/v1/profile/educations/{$id}", [
            'degree' => 'MSc',
        ], self::SPA_HEADERS)->assertStatus(200)
            ->assertJsonPath('education.degree', 'MSc');

        $this->deleteJson("/api/v1/profile/educations/{$id}", [], self::SPA_HEADERS)
            ->assertStatus(200);

        $this->getJson('/api/v1/profile/educations', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(0, 'educations');
    }

    public function test_experience_crud_with_current_flag(): void
    {
        $this->registerAndLogin();

        $create = $this->postJson('/api/v1/profile/experiences', [
            'company' => 'ACME Corp',
            'title' => 'Engineer',
            'start_date' => '2020-01-01',
            'is_current' => true,
        ], self::SPA_HEADERS);

        $create->assertStatus(201)
            ->assertJsonPath('experience.is_current', true)
            ->assertJsonPath('experience.end_date', null);

        $id = $create->json('experience.id');

        $this->deleteJson("/api/v1/profile/experiences/{$id}", [], self::SPA_HEADERS)
            ->assertStatus(200);
    }

    public function test_skills_add_remove(): void
    {
        $this->registerAndLogin();

        $this->postJson('/api/v1/profile/skills', ['skill' => 'PHP'], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('skills', ['PHP']);

        $this->postJson('/api/v1/profile/skills', ['skill' => 'PHP'], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('skills', ['PHP']);

        $this->deleteJson('/api/v1/profile/skills/' . urlencode('PHP'), [], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('skills', []);
    }

    public function test_resume_upload_download_delete(): void
    {
        Storage::fake('local');
        $this->registerAndLogin();

        $file = UploadedFile::fake()->create('cv.pdf', 100, 'application/pdf');

        $upload = $this->post('/api/v1/profile/resumes', ['file' => $file], array_merge(self::SPA_HEADERS, [
            'Accept' => 'application/json',
        ]));

        $upload->assertStatus(201);
        $id = $upload->json('resume.id');
        $this->assertNotNull($id);

        $this->getJson('/api/v1/profile/resumes', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'resumes');

        $download = $this->get("/api/v1/profile/resumes/{$id}/download", self::SPA_HEADERS);
        $download->assertStatus(200);

        $this->deleteJson("/api/v1/profile/resumes/{$id}", [], self::SPA_HEADERS)
            ->assertStatus(200);

        $this->getJson('/api/v1/profile/resumes', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(0, 'resumes');
    }

    public function test_resume_rejects_non_pdf_docx(): void
    {
        Storage::fake('local');
        $this->registerAndLogin();

        $file = UploadedFile::fake()->create('evil.exe', 100, 'application/octet-stream');

        $response = $this->post('/api/v1/profile/resumes', ['file' => $file], array_merge(self::SPA_HEADERS, [
            'Accept' => 'application/json',
        ]));

        $response->assertStatus(422);
    }

    public function test_resume_rejects_oversized_file(): void
    {
        Storage::fake('local');
        $this->registerAndLogin();

        $file = UploadedFile::fake()->create('big.pdf', 6000, 'application/pdf');

        $response = $this->post('/api/v1/profile/resumes', ['file' => $file], array_merge(self::SPA_HEADERS, [
            'Accept' => 'application/json',
        ]));

        $response->assertStatus(422);
    }

    public function test_cross_user_cannot_access_education(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();

        $edu = $userA->educations()->create([
            'institution' => 'A Uni',
            'degree' => 'BSc',
        ]);

        $this->actingAs($userB);

        $this->putJson("/api/v1/profile/educations/{$edu->id}", ['degree' => 'Hacked'], self::SPA_HEADERS)
            ->assertStatus(403);
        $this->deleteJson("/api/v1/profile/educations/{$edu->id}", [], self::SPA_HEADERS)
            ->assertStatus(403);
    }

    public function test_cross_user_cannot_download_resume(): void
    {
        Storage::fake('local');
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();

        $file = UploadedFile::fake()->create('secret.pdf', 50, 'application/pdf');
        $path = $file->storeAs('resumes/' . $userA->id, 'secret.pdf', 'local');
        $resume = $userA->resumes()->create([
            'original_name' => 'secret.pdf',
            'stored_path' => $path,
            'mime_type' => 'application/pdf',
            'size' => $file->getSize(),
        ]);

        $this->actingAs($userB);

        $this->get("/api/v1/profile/resumes/{$resume->id}/download", self::SPA_HEADERS)
            ->assertStatus(403);
        $this->deleteJson("/api/v1/profile/resumes/{$resume->id}", [], self::SPA_HEADERS)
            ->assertStatus(403);
    }
}
