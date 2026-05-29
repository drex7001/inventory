<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Enums\Inventory\MovementType;
use App\Http\Requests\Inventory\AdjustmentRequest;
use App\Services\Inventory\LedgerWriter;
use Illuminate\Http\JsonResponse;

class AdjustmentController extends BaseInventoryController
{
    public function store(AdjustmentRequest $request, LedgerWriter $ledgerWriter): JsonResponse
    {
        $movementType = $request->input('movement_type')
            ? MovementType::from($request->string('movement_type')->toString())
            : ($request->string('direction')->toString() === 'out' ? MovementType::AdjustmentOut : MovementType::AdjustmentIn);

        return $this->ledgerResponse($ledgerWriter->write(
            tenant: $this->tenant($request),
            movementType: $movementType,
            skuCode: $request->string('sku_code')->toString(),
            locationCode: $request->string('location_code')->toString(),
            actorRef: $request->string('actor_ref')->toString(),
            quantity: $request->integer('quantity'),
            idempotencyKey: (string) $request->header('Idempotency-Key', ''),
            direction: $request->input('direction'),
            reasonCode: $request->input('reason_code'),
            sourceType: $request->input('source_type'),
            sourceId: $request->input('source_id'),
            correlationId: $request->input('correlation_id'),
            occurredAt: $request->input('occurred_at'),
            metadata: $request->input('metadata') ?? [],
        ));
    }
}
