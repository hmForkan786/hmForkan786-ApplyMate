<?php

namespace App\Console\Commands;

use App\Models\User;
use Illuminate\Console\Command;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\Validator;

use function Laravel\Prompts\password;
use function Laravel\Prompts\text;

class CreateAdminUser extends Command
{
    /**
     * Narrowly scoped interactive provisioning for exactly one dedicated admin user.
     * Never hardcodes credentials and never modifies existing users.
     */
    protected $signature = 'app:create-admin-user';

    protected $description = 'Interactively create one new dedicated admin user (does not modify existing users)';

    public function handle(): int
    {
        $this->info('Create a dedicated ApplyMate admin account (interactive).');
        $this->line('This will create exactly one NEW user with admin authorization.');
        $this->line('Existing users will not be modified.');

        $name = trim((string) text(
            label: 'Admin display name',
            required: 'Display name is required.',
            validate: fn (string $value) => trim($value) === '' ? 'Display name is required.' : null,
        ));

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

        $pwd = (string) password(
            label: 'Admin password',
            required: 'Password is required.',
            validate: fn (string $value) => strlen($value) < 8 ? 'Password must be at least 8 characters.' : null,
        );

        $confirm = (string) password(
            label: 'Confirm admin password',
            required: 'Password confirmation is required.',
        );

        if (! hash_equals($pwd, $confirm)) {
            $this->error('Passwords do not match. No account was created.');
            return self::FAILURE;
        }

        // Final uniqueness/validation guard before creation.
        $validator = Validator::make(
            ['name' => $name, 'email' => $email, 'password' => $pwd],
            [
                'name' => ['required', 'string', 'max:255'],
                'email' => ['required', 'email', 'max:255', 'unique:users,email'],
                'password' => ['required', 'string', 'min:8'],
            ]
        );
        if ($validator->fails()) {
            foreach ($validator->errors()->all() as $msg) {
                $this->error($msg);
            }
            $this->error('No account was created.');
            return self::FAILURE;
        }

        if (User::where('email', $email)->exists()) {
            $this->error('That email address is already registered. No account was created.');
            return self::FAILURE;
        }

        $user = User::create([
            'name' => $name,
            'email' => $email,
            'password' => Hash::make($pwd),
            'is_admin' => true,
        ]);

        $this->info('Dedicated admin account created successfully.');
        $this->line('User ID: ' . $user->id);
        $this->line('Email: ' . $user->email);
        $this->line('Admin: ' . ($user->is_admin ? 'yes' : 'no'));
        $this->line('No existing users were modified.');

        return self::SUCCESS;
    }
}
