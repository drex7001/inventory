<?php

namespace App\Http\Requests\Inventory;

use Illuminate\Foundation\Http\FormRequest;

class LegacySnapshotImportRequest extends FormRequest
{
    public function authorize(): bool
    {
        return true;
    }

    public function rules(): array
    {
        return [
            'source_name' => ['required', 'string', 'max:255'],
            'source_table' => ['nullable', 'string', 'max:255'],
            'source_document' => ['nullable', 'string', 'max:255'],
            'metadata' => ['nullable', 'array'],
            'rows' => ['required', 'array'],
            'rows.*.sku_code' => ['required', 'string', 'max:255'],
            'rows.*.location_code' => ['required', 'string', 'max:255'],
            'rows.*.quantity' => ['required', 'integer', 'min:0'],
            'rows.*.metadata' => ['nullable', 'array'],
        ];
    }
}
