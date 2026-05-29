<?php

namespace App\Http\Requests\Inventory;

use Illuminate\Foundation\Http\FormRequest;
use Illuminate\Validation\Rule;

class AdjustmentRequest extends FormRequest
{
    public function authorize(): bool
    {
        return true;
    }

    public function rules(): array
    {
        return [
            'sku_code' => ['required', 'string', 'max:255'],
            'location_code' => ['required', 'string', 'max:255'],
            'movement_type' => ['nullable', Rule::in(['adjustment_in', 'adjustment_out', 'damage', 'loss', 'correction'])],
            'direction' => ['required_without:movement_type', 'nullable', Rule::in(['in', 'out'])],
            'quantity' => ['required', 'integer', 'min:1'],
            'reason_code' => ['nullable', 'string', 'max:255'],
            'actor_ref' => ['required', 'string', 'max:255'],
            'source_type' => ['nullable', 'string', 'max:255'],
            'source_id' => ['nullable', 'string', 'max:255'],
            'correlation_id' => ['nullable', 'string', 'max:255'],
            'occurred_at' => ['nullable', 'date'],
            'metadata' => ['nullable', 'array'],
        ];
    }
}
