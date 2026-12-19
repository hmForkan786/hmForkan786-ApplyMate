<?php

namespace App\Console\Commands;

use App\Models\Role;
use App\Models\User;
use Database\Seeders\RolesAndPermissionsSeeder;
use Illuminate\Console\Command;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\Validator;
use Illuminate\Validation\Rules\Password;

use function Laravel\Prompts\password;
use function Laravel\Prompts\text;

class CreateAdminUser extends Command
{
    /**
     * Narrowly scoped provisioning for exactly one dedicated admin user.
     * Never hardcodes credentials and never modifies existing users.
     *
     * Values are resolved in this order: CLI options, APPLYMATE_ADMIN_*
     * environment variables, then interactive prompts (when attached to a
     * terminal). The legacy name `app:create-admin-user` remains an alias.
     */
    protected $signature = 'applymate:create-admin {--name=} {--email=} {--password=} {--super-admin : Grant the super-admin role instead of admin}';

    protected $aliases = ['app:create-admin-user'];

    protected $description = 'Create one new dedicated admin user from options, environment, or interactive prompts (does not modify existing users)';

    public function handle(): int
    {
        $interactive = $this->input->isInteractive();

        $name = trim((string) ($this->option('name') ?: env('APPLYMATE_ADMIN_NAME', '')));
        if ($name === '' && $interactive) {
            $name = trim((string) text(
                label: 'Admin display name',
                required: 'Display name is required.',
                validate: fn (string $value) => trim($value) === '' ? 'Display name is required.' : null,
            ));
        }

        $email = trim((string) ($this->option('email') ?: env('APPLYMATE_ADMIN_EMAIL', '')));
        if ($email === '' && $interactive) {
            $email = trim((string) text(
                label: 'Admin email address',
                required: 'Email address is required.',
                validate: function (string $value): ?string {
                    $value = trim($value);
                    $v = Validator::make(['email' => $value], ['email' => ['required', 'email', 'max:255']]);
                    if ($v->fails()) {
                        return $v->errors()->first('email') ?: 'A valid email address is required.';
                    }
                    if (User::where('email', $value)->exists()) {
                        return 'That email address is already registered.';
                    }
                    return null;
                },
            ));
        }

        $pwd = (string) ($this->option('password') ?: env('APPLYMATE_ADMIN_PASSWORD', ''));
        $confirmRequired = false;
        if ($pwd === '' && $interactive) {
            $pwd = (string) password(
                label: 'Admin password',
                required: 'Password is required.',
                validate: function (string $value): ?string {
                    $v = Validator::make(
                        ['password' => $value],
                        ['password' => ['required', 'string', Password::defaults()]],
                    );

                    return $v->fails()
                        ? ($v->errors()->first('password') ?: 'Password does not meet the policy.')
                        : null;
                },
            );
            $confirmRequired = true;
        }

        if ($name === '' || $email === '' || $pwd === '') {
            $this->error('Missing required admin values. Provide --name/--email/--password, set APPLYMATE_ADMIN_NAME, APPLYMATE_ADMIN_EMAIL and APPLYMATE_ADMIN_PASSWORD, or run interactively.');

            return self::FAILURE;
        }

        if ($confirmRequired) {
            $confirm = (string) password(
                label: 'Confirm admin password',
                required: 'Password confirmation is required.',
            );
            if (! hash_equals($pwd, $confirm)) {
                $this->error('Passwords do not match. No account was created.');

                return self::FAILURE;
            }
        }

        $validator = Validator::make(
            ['name' => $name, 'email' => $email, 'password' => $pwd],
            [
                'name' => ['required', 'string', 'max:255'],
                'email' => ['required', 'email', 'max:255', 'unique:users,email'],
                'password' => ['required', 'string', Password::defaults()],
            ]
        );
        if ($validator->fails()) {
            foreach ($validator->errors()->all() as $msg) {
                $this->error($msg);
            }
            $this->error('No account was created.');

            return self::FAILURE;
        }

        // Idempotent: roles/permissions exist before the role is attached,
        // even on a database that was migrated before RBAC seeding ran.
        (new RolesAndPermissionsSeeder)->run();

        $roleName = $this->option('super-admin') ? 'super-admin' : 'admin';

        $user = User::create([
            'name' => $name,
            'email' => $email,
            'password' => Hash::make($pwd),
        ]);
        // Privileged account state is intentionally not mass-assignable.
        $user->forceFill(['is_admin' => true])->save();

        $role = Role::where('name', $roleName)->first();
        if ($role) {
            $user->roles()->sync([$role->id]);
        }

        $this->info('Dedicated admin account created successfully.');
        $this->line('User ID: '.$user->id);
        $this->line('Email: '.$user->email);
        $this->line('Admin: '.($user->is_admin ? 'yes' : 'no'));
        $this->line('Role: '.$roleName);
        $this->line('No existing users were modified.');

        return self::SUCCESS;
    }
}
