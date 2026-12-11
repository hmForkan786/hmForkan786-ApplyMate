<?php

namespace Database\Seeders;

use App\Models\User;
use Illuminate\Database\Seeder;

class DatabaseSeeder extends Seeder
{
    /**
     * Seed the application's database.
     *
     * RBAC roles/permissions are always seeded (idempotently). The demo
     * test user is created only in local/testing environments — never in
     * production — and only once, so re-running db:seed is safe.
     */
    public function run(): void
    {
        $this->call(RolesAndPermissionsSeeder::class);

        if (in_array(config('app.env'), ['local', 'testing'], true)
            && ! User::where('email', 'test@example.com')->exists()) {
            User::factory()->create([
                'name' => 'Test User',
                'email' => 'test@example.com',
            ]);
        }
    }
}
