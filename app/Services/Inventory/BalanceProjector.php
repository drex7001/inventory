<?php

namespace App\Services\Inventory;

use App\Exceptions\Inventory\NegativeOnHandException;
use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\Tenant;

class BalanceProjector
{
    public function apply(Tenant $tenant, Sku $sku, Location $location, int $quantityDelta): BalanceProjection
    {
        $balance = InventoryBalance::query()
            ->where('tenant_id', $tenant->id)
            ->where('sku_id', $sku->id)
            ->where('location_id', $location->id)
            ->lockForUpdate()
            ->first();

        if (! $balance) {
            $balance = new InventoryBalance([
                'tenant_id' => $tenant->id,
                'sku_id' => $sku->id,
                'location_id' => $location->id,
                'on_hand' => 0,
                'reserved' => 0,
                'committed' => 0,
                'damaged' => 0,
                'lost' => 0,
                'safety_stock' => 0,
            ]);
        }

        $resultingOnHand = (int) $balance->on_hand + $quantityDelta;

        if ($resultingOnHand < 0) {
            throw new NegativeOnHandException([
                'sku_code' => $sku->sku_code,
                'location_code' => $location->location_code,
                'current_on_hand' => (int) $balance->on_hand,
                'quantity_delta' => $quantityDelta,
            ]);
        }

        $balance->on_hand = $resultingOnHand;
        $balance->save();

        return new BalanceProjection($balance, $resultingOnHand);
    }
}
