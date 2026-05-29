<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Http\Controllers\Controller;
use App\Models\Inventory\Tenant;
use App\Services\Inventory\LedgerWriteResult;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

abstract class BaseInventoryController extends Controller
{
    protected function tenant(Request $request): Tenant
    {
        return $request->attributes->get('inventory_tenant');
    }

    protected function ledgerResponse(LedgerWriteResult $result): JsonResponse
    {
        $entry = $result->entry;

        return response()->json([
            'data' => [
                'ledger_entry_id' => $entry->id,
                'movement_type' => $entry->movement_type->value,
                'sku_code' => $entry->sku->sku_code,
                'location_code' => $entry->location->location_code,
                'quantity_delta' => (int) $entry->quantity_delta,
                'resulting_on_hand' => (int) $entry->resulting_on_hand,
            ],
            'meta' => [
                'idempotent_replay' => $result->idempotentReplay,
            ],
        ], $result->idempotentReplay ? 200 : 201);
    }
}
