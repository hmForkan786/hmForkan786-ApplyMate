<?php

namespace App\Http\Resources;

use App\Models\User;
use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\JsonResource;

/** @mixin User */
class UserResource extends JsonResource
{
    private function iso(mixed $value): ?string
    {
        if ($value === null) {
            return null;
        }

        return is_object($value) && method_exists($value, 'toIso8601String')
            ? $value->toIso8601String()
            : (string) $value;
    }

    /** @return array<string, mixed> */
    public function toArray(Request $request): array
    {
        return [
            'id' => $this->id,
            'name' => $this->name,
            'email' => $this->email,
            'roles' => $this->roleNames(),
            'is_super_admin' => $this->isSuperAdmin(),
            'status' => $this->suspended_at === null ? 'active' : 'suspended',
            'suspended_at' => $this->iso($this->suspended_at),
            'created_at' => $this->iso($this->created_at),
            'updated_at' => $this->iso($this->updated_at),
        ];
    }
}
