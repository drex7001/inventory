<?php

namespace App\Http\Requests\Inventory;

use Illuminate\Foundation\Http\FormRequest;

class ReplayVerifyRequest extends FormRequest
{
    public function authorize(): bool
    {
        return true;
    }

    public function rules(): array
    {
        return [
            'sku_code' => ['nullable', 'string', 'max:255'],
            'location_code' => ['nullable', 'string', 'max:255'],
        ];
    }
}
