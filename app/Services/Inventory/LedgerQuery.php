<?php

namespace App\Services\Inventory;

use App\Exceptions\Inventory\ReferenceNotFoundException;
use App\Models\Inventory\InventoryActor;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\StockLedgerEntry;
use App\Models\Inventory\Tenant;

class LedgerQuery
{
    public function search(Tenant $tenant, array $filters): array
    {
        $perPage = $this->perPage($filters);
        $sku = $this->resolveSku($tenant, $filters['sku_code'] ?? null);
        $location = $this->resolveLocation($tenant, $filters['location_code'] ?? null);
        $actor = $this->resolveActor($tenant, $filters['actor_ref'] ?? null);

        $query = StockLedgerEntry::query()
            ->with(['sku', 'location', 'actor'])
            ->where('tenant_id', $tenant->id)
            ->when($sku, fn ($query) => $query->where('sku_id', $sku->id))
            ->when($location, fn ($query) => $query->where('location_id', $location->id))
            ->when($actor, fn ($query) => $query->where('actor_id', $actor->id))
            ->when($filters['movement_type'] ?? null, fn ($query, $movementType) => $query->where('movement_type', $movementType))
            ->when($filters['source_type'] ?? null, fn ($query, $sourceType) => $query->where('source_type', $sourceType))
            ->when($filters['source_id'] ?? null, fn ($query, $sourceId) => $query->where('source_id', $sourceId))
            ->when($filters['from'] ?? null, fn ($query, $from) => $query->where('occurred_at', '>=', $from))
            ->when($filters['to'] ?? null, fn ($query, $to) => $query->where('occurred_at', '<=', $to))
            ->orderByDesc('occurred_at')
            ->orderByDesc('id');

        $paginator = $query->paginate($perPage);

        return [
            'data' => collect($paginator->items())->map(fn (StockLedgerEntry $entry): array => [
                'ledger_entry_id' => $entry->id,
                'movement_type' => $entry->movement_type->value,
                'sku_code' => $entry->sku->sku_code,
                'location_code' => $entry->location->location_code,
                'actor_ref' => $entry->actor->external_ref,
                'reason_code' => $entry->reason_code,
                'idempotency_key' => $entry->idempotency_key,
                'correlation_id' => $entry->correlation_id,
                'source_type' => $entry->source_type,
                'source_id' => $entry->source_id,
                'quantity_delta' => (int) $entry->quantity_delta,
                'resulting_on_hand' => (int) $entry->resulting_on_hand,
                'occurred_at' => $entry->occurred_at->toJSON(),
            ])->values()->all(),
            'meta' => [
                'page' => $paginator->currentPage(),
                'per_page' => $perPage,
                'total' => $paginator->total(),
            ],
        ];
    }

    private function resolveSku(Tenant $tenant, ?string $skuCode): ?Sku
    {
        if (! is_string($skuCode) || trim($skuCode) === '') {
            return null;
        }

        $sku = Sku::query()->where('tenant_id', $tenant->id)->where('sku_code', $skuCode)->first();

        if (! $sku) {
            throw new ReferenceNotFoundException('sku', ['sku_code' => $skuCode]);
        }

        return $sku;
    }

    private function resolveLocation(Tenant $tenant, ?string $locationCode): ?Location
    {
        if (! is_string($locationCode) || trim($locationCode) === '') {
            return null;
        }

        $location = Location::query()->where('tenant_id', $tenant->id)->where('location_code', $locationCode)->first();

        if (! $location) {
            throw new ReferenceNotFoundException('location', ['location_code' => $locationCode]);
        }

        return $location;
    }

    private function resolveActor(Tenant $tenant, ?string $actorRef): ?InventoryActor
    {
        if (! is_string($actorRef) || trim($actorRef) === '') {
            return null;
        }

        $actor = InventoryActor::query()->where('tenant_id', $tenant->id)->where('external_ref', $actorRef)->first();

        if (! $actor) {
            throw new ReferenceNotFoundException('actor', ['actor_ref' => $actorRef]);
        }

        return $actor;
    }

    private function perPage(array $filters): int
    {
        $default = (int) config('inventory.pagination.default_per_page', 50);
        $max = (int) config('inventory.pagination.max_per_page', 200);

        return min(max((int) ($filters['per_page'] ?? $default), 1), $max);
    }
}
