<?php

namespace App\Services\Inventory;

use App\Exceptions\Inventory\ReferenceNotFoundException;
use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\Tenant;

class BalanceQuery
{
    public function __construct(private readonly SellableQuantity $sellableQuantity) {}

    public function search(Tenant $tenant, array $filters): array
    {
        $perPage = $this->perPage($filters);
        $sku = $this->resolveSku($tenant, $filters['sku_code'] ?? null);
        $location = $this->resolveLocation($tenant, $filters['location_code'] ?? null);
        $active = array_key_exists('active', $filters) ? filter_var($filters['active'], FILTER_VALIDATE_BOOL, FILTER_NULL_ON_FAILURE) : null;

        $query = InventoryBalance::query()
            ->with(['sku', 'location'])
            ->where('tenant_id', $tenant->id)
            ->when($sku, fn ($query) => $query->where('sku_id', $sku->id))
            ->when($location, fn ($query) => $query->where('location_id', $location->id))
            ->when($active !== null, function ($query) use ($active): void {
                $query->whereHas('sku', fn ($skuQuery) => $skuQuery->where('active', $active))
                    ->whereHas('location', fn ($locationQuery) => $locationQuery->where('active', $active));
            })
            ->orderBy('id');

        $paginator = $query->paginate($perPage);
        $items = collect($paginator->items())->map(fn (InventoryBalance $balance): array => $this->serialize($balance))->values()->all();

        if ($sku && $location && count($items) === 0 && ($active === null || ((bool) $sku->active === $active && (bool) $location->active === $active))) {
            $items[] = $this->zeroBalance($sku, $location);
        }

        return [
            'data' => $items,
            'meta' => [
                'page' => $paginator->currentPage(),
                'per_page' => $perPage,
                'total' => $paginator->total(),
            ],
        ];
    }

    private function serialize(InventoryBalance $balance): array
    {
        return [
            'sku_code' => $balance->sku->sku_code,
            'location_code' => $balance->location->location_code,
            'on_hand' => (int) $balance->on_hand,
            'reserved' => (int) $balance->reserved,
            'committed' => (int) $balance->committed,
            'damaged' => (int) $balance->damaged,
            'lost' => (int) $balance->lost,
            'safety_stock' => (int) $balance->safety_stock,
            'sellable' => $this->sellableQuantity->fromBalance($balance),
            'last_ledger_entry_id' => $balance->last_ledger_entry_id,
        ];
    }

    private function zeroBalance(Sku $sku, Location $location): array
    {
        return [
            'sku_code' => $sku->sku_code,
            'location_code' => $location->location_code,
            'on_hand' => 0,
            'reserved' => 0,
            'committed' => 0,
            'damaged' => 0,
            'lost' => 0,
            'safety_stock' => 0,
            'sellable' => 0,
            'last_ledger_entry_id' => null,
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

    private function perPage(array $filters): int
    {
        $default = (int) config('inventory.pagination.default_per_page', 50);
        $max = (int) config('inventory.pagination.max_per_page', 200);

        return min(max((int) ($filters['per_page'] ?? $default), 1), $max);
    }
}
