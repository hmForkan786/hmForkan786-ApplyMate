<?php

namespace Tests\Feature\Admin;

use App\Models\AuditLog;
use App\Models\Role;
use App\Models\User;
use App\Services\SystemSettingsService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;

class AuditAndSettingsTest extends TestCase
{
    use RefreshDatabase;

    private function superAdmin(): User
    {
        $user = User::factory()->create(['is_admin' => true]);
        $user->roles()->sync([Role::where('name', 'super-admin')->firstOrFail()->id]);

        return $user;
    }

    private function plainAdmin(): User
    {
        $user = User::factory()->create(['is_admin' => true]);
        $user->roles()->sync([Role::where('name', 'admin')->firstOrFail()->id]);

        return $user;
    }

    public function test_audit_logs_are_admin_only(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => false]));
        $this->getJson('/api/v1/admin/audit-logs')->assertStatus(403);
    }

    public function test_settings_have_safe_defaults_and_are_visible_to_admins(): void
    {
        Sanctum::actingAs($this->plainAdmin());

        $this->getJson('/api/v1/admin/system-settings')
            ->assertOk()
            ->assertJsonPath('settings.registration_enabled', true)
            ->assertJsonPath('settings.recommended_min_score', 60)
            ->assertJsonPath('can_edit', false);
    }

    public function test_only_super_admin_can_change_settings(): void
    {
        Sanctum::actingAs($this->plainAdmin());

        $this->putJson('/api/v1/admin/system-settings', ['registration_enabled' => false])
            ->assertStatus(403);
        $this->assertTrue(SystemSettingsService::registrationEnabled());
    }

    public function test_invalid_setting_values_are_rejected(): void
    {
        Sanctum::actingAs($this->superAdmin());

        $this->putJson('/api/v1/admin/system-settings', ['recommended_min_score' => 150])
            ->assertStatus(422)
            ->assertJsonValidationErrors('recommended_min_score');
        $this->putJson('/api/v1/admin/system-settings', [])->assertStatus(422);
    }

    public function test_disabling_registration_blocks_sign_up_and_change_is_audited(): void
    {
        $admin = $this->superAdmin();
        Sanctum::actingAs($admin);

        $this->putJson('/api/v1/admin/system-settings', ['registration_enabled' => false])
            ->assertOk()
            ->assertJsonPath('settings.registration_enabled', false);

        $log = AuditLog::where('event', 'settings.updated')->latest('id')->firstOrFail();
        $this->assertSame($admin->email, $log->actor_email);
        $this->assertSame(
            ['from' => true, 'to' => false],
            $log->context['changes']['registration_enabled'],
        );

        $this->app['auth']->forgetGuards();
        $this->withHeaders(['Origin' => 'http://localhost', 'Referer' => 'http://localhost/'])
            ->postJson('/api/v1/auth/register', [
            'name' => 'New Person',
            'email' => 'new.person@example.test',
            'password' => 'Str0ng-pass-123',
            'password_confirmation' => 'Str0ng-pass-123',
        ])->assertStatus(403)
            ->assertJsonFragment(['message' => 'New account registration is currently disabled by the administrator.']);

        $this->assertDatabaseMissing('users', ['email' => 'new.person@example.test']);
    }

    public function test_audit_log_lists_recorded_events_for_admins(): void
    {
        Sanctum::actingAs($this->superAdmin());
        $this->putJson('/api/v1/admin/system-settings', ['recommended_min_score' => 70])->assertOk();

        $this->getJson('/api/v1/admin/audit-logs?event=settings.updated')
            ->assertOk()
            ->assertJsonPath('data.data.0.event', 'settings.updated')
            ->assertJsonStructure(['data' => ['data' => [['id', 'event', 'actor_email', 'context', 'created_at']]], 'events']);
    }

    public function test_dashboard_uses_the_configured_recommended_threshold(): void
    {
        Sanctum::actingAs($this->superAdmin());
        $this->putJson('/api/v1/admin/system-settings', ['recommended_min_score' => 85])->assertOk();

        $this->getJson('/api/v1/dashboard')
            ->assertOk()
            ->assertJsonPath('recommended_min_score', 85);
    }
}
