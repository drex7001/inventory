<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Enums\Inventory\MovementType;
use App\Http\Requests\Inventory\OpeningBalanceRequest;
use App\Services\Inventory\LedgerWriter;
use Illuminate\Http\JsonResponse;

class OpeningBalanceController extends BaseInventoryController
{
    public function store(OpeningBalanceRequest $request, LedgerWriter $ledgerWriter): JsonResponse
    {
        return $this->ledgerResponse($ledgerWriter->write(
            tenant: $this->tenant($request),
            movementType: MovementType::OpeningBalance,
            skuCode: $request->string('sku_code')->toString(),
            locationCode: $request->string('location_code')->toString(),
            actorRef: $request->string('actor_ref')->toString(),
            quantity: $request->integer('quantity'),
            idempotencyKey: (string) $request->header('Idempotency-Key', ''),
            sourceType: $request->input('source_type'),
            sourceId: $request->input('source_id'),
            correlationId: $request->input('correlation_id'),
            occurredAt: $request->input('occurred_at'),
            metadata: $request->input('metadata') ?? [],
        ));
    }
}
