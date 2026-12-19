<?php

namespace App\Services;

use App\Models\SystemSetting;
use App\Models\User;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Validator;

/**
 * Whitelisted, persisted system settings. Only keys listed in DEFINITIONS can
 * be read or changed; every change is recorded in the audit trail.
 */
class SystemSettingsService
{
    /** @var array<string, array{default: bool|int, rules: array<int, string>, label: string}> */
    public const DEFINITIONS = [
        'registration_enabled' => [
            'default' => true,
            'rules' => ['boolean'],
            'label' => 'Allow new account registration',
        ],
        'recommended_min_score' => [
            'default' => 60,
            'rules' => ['integer', 'min:0', 'max:100'],
            'label' => 'Minimum match score for recommended jobs',
        ],
    ];

    /** @return array<string, bool|int> */
    public static function all(): array
    {
        $stored = SystemSetting::query()->pluck('value', 'key')->all();
        $values = [];
        foreach (self::DEFINITIONS as $key => $definition) {
            $values[$key] = array_key_exists($key, $stored) ? $stored[$key] : $definition['default'];
        }

        return $values;
    }

    public static function registrationEnabled(): bool
    {
        return (bool) self::all()['registration_enabled'];
    }

    public static function recommendedMinScore(): int
    {
        return (int) self::all()['recommended_min_score'];
    }

    /**
     * @param array<string, mixed> $changes
     * @return array<string, bool|int>
     */
    public static function update(array $changes, User $actor): array
    {
        $rules = [];
        foreach (array_keys($changes) as $key) {
            if (! array_key_exists($key, self::DEFINITIONS)) {
                throw new \InvalidArgumentException('Unknown setting: '.$key);
            }
            $rules[$key] = self::DEFINITIONS[$key]['rules'];
        }

        $validated = Validator::make($changes, $rules)->validate();
        $before = self::all();

        DB::transaction(function () use ($validated, $actor): void {
            foreach ($validated as $key => $value) {
                SystemSetting::updateOrCreate(
                    ['key' => $key],
                    ['value' => $value, 'updated_by' => $actor->id],
                );
            }
        });

        $after = self::all();
        $changed = [];
        foreach (array_keys($validated) as $key) {
            if ($before[$key] !== $after[$key]) {
                $changed[$key] = ['from' => $before[$key], 'to' => $after[$key]];
            }
        }

        if ($changed !== []) {
            AuditLogger::record('settings.updated', null, ['changes' => $changed], $actor);
        }

        return $after;
    }
}
