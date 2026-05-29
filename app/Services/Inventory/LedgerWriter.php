<?php

namespace App\Services\Inventory;

use App\Enums\Inventory\MovementType;
use App\Exceptions\Inventory\IdempotencyConflictException;
use App\Exceptions\Inventory\InvalidMovementException;
use App\Exceptions\Inventory\MissingIdempotencyKeyException;
use App\Exceptions\Inventory\ReasonRequiredException;
use App\Exceptions\Inventory\ReferenceNotFoundException;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\StockLedgerEntry;
use App\Models\Inventory\Tenant;
use Carbon\CarbonImmutable;
use Illuminate\Support\Facades\DB;

class LedgerWriter
{
    public function __construct(
        private readonly BalanceProjector $balanceProjector,
        private readonly InventoryActorResolver $actorResolver,
        private readonly InventoryPayloadHasher $payloadHasher,
    ) {}

    public function write(
        Tenant $tenant,
        MovementType $movementType,
        string $skuCode,
        string $locationCode,
        string $actorRef,
        int $quantity,
        string $idempotencyKey,
        ?string $direction = null,
        ?string $reasonCode = null,
        ?string $sourceType = null,
        ?string $sourceId = null,
        ?string $correlationId = null,
        ?string $occurredAt = null,
        array $metadata = [],
    ): LedgerWriteResult {
        $idempotencyKey = trim($idempotencyKey);

        if ($idempotencyKey === '') {
            throw new MissingIdempotencyKeyException;
        }

        if (trim($actorRef) === '') {
            throw new InvalidMovementException('Actor reference is required.');
        }

        if ($quantity <= 0) {
            throw new InvalidMovementException('Movement quantity must be greater than zero.');
        }

        if ($movementType->requiresReasonCode() && (! is_string($reasonCode) || trim($reasonCode) === '')) {
            throw new ReasonRequiredException;
        }

        $quantityDelta = $movementType->signedDelta($quantity, $direction);

        if ($quantityDelta === 0) {
            throw new InvalidMovementException('Movement quantity delta cannot be zero.');
        }

        $payloadHash = $this->payloadHasher->hash([
            'sku_code' => $skuCode,
            'location_code' => $locationCode,
            'actor_ref' => $actorRef,
            'movement_type' => $movementType->value,
            'quantity_delta' => $quantityDelta,
            'source_type' => $sourceType,
            'source_id' => $sourceId,
            'reason_code' => $reasonCode,
            'correlation_id' => $correlationId,
            'occurred_at' => $occurredAt,
            'metadata' => $metadata,
        ]);

        return DB::transaction(function () use (
            $tenant,
            $movementType,
            $skuCode,
            $locationCode,
            $actorRef,
            $quantityDelta,
            $idempotencyKey,
            $payloadHash,
            $reasonCode,
            $sourceType,
            $sourceId,
            $correlationId,
            $occurredAt,
            $metadata,
        ): LedgerWriteResult {
            $existing = StockLedgerEntry::query()
                ->where('tenant_id', $tenant->id)
                ->where('idempotency_key', $idempotencyKey)
                ->lockForUpdate()
                ->first();

            if ($existing) {
                if ($existing->payload_hash !== $payloadHash) {
                    throw new IdempotencyConflictException(['idempotency_key' => $idempotencyKey]);
                }

                return new LedgerWriteResult($existing->load(['sku', 'location', 'actor']), true);
            }

            $sku = Sku::query()
                ->where('tenant_id', $tenant->id)
                ->where('sku_code', $skuCode)
                ->where('active', true)
                ->first();

            if (! $sku) {
                throw new ReferenceNotFoundException('sku', ['sku_code' => $skuCode]);
            }

            $location = Location::query()
                ->where('tenant_id', $tenant->id)
                ->where('location_code', $locationCode)
                ->where('active', true)
                ->first();

            if (! $location) {
                throw new ReferenceNotFoundException('location', ['location_code' => $locationCode]);
            }

            $actor = $this->actorResolver->resolve($tenant, $actorRef);
            $projection = $this->balanceProjector->apply($tenant, $sku, $location, $quantityDelta);

            $entry = StockLedgerEntry::query()->create([
                'tenant_id' => $tenant->id,
                'sku_id' => $sku->id,
                'location_id' => $location->id,
                'actor_id' => $actor->id,
                'movement_type' => $movementType->value,
                'quantity_delta' => $quantityDelta,
                'resulting_on_hand' => $projection->resultingOnHand,
                'source_type' => $sourceType,
                'source_id' => $sourceId,
                'reason_code' => $reasonCode,
                'idempotency_key' => $idempotencyKey,
                'payload_hash' => $payloadHash,
                'correlation_id' => $correlationId,
                'occurred_at' => $occurredAt ? CarbonImmutable::parse($occurredAt)->utc() : now(),
                'metadata' => $metadata,
            ]);

            $projection->balance->last_ledger_entry_id = $entry->id;
            $projection->balance->save();

            return new LedgerWriteResult($entry->load(['sku', 'location', 'actor']), false);
        });
    }
}
