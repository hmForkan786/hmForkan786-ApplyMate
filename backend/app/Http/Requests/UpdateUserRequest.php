<?php

namespace App\Http\Requests;

use Illuminate\Foundation\Http\FormRequest;

class UpdateUserRequest extends FormRequest
{
    public function authorize(): bool
    {
        $target = $this->route('user');

        return $this->user() !== null && is_object($target) && $this->user()->can('update', $target);
    }

    /** @return array<string, mixed> */
    public function rules(): array
    {
        $id = $this->route('user')?->id ?? 0;

        return [
            'name' => ['sometimes', 'required', 'string', 'max:255'],
            'email' => ['sometimes', 'required', 'email', 'max:255', 'unique:users,email,' . $id],
        ];
    }
}
