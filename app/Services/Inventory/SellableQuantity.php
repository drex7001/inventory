<?php

namespace App\Services\Inventory;

use App\Models\Inventory\InventoryBalance;

class SellableQuantity
{
    public function fromBalance(InventoryBalance $balance): int
    {
        return $this->calculate(
            (int) $balance->on_hand,
            (int) $balance->reserved,
            (int) $balance->committed,
            (int) $balance->damaged,
            (int) $balance->lost,
            (int) $balance->safety_stock,
        );
    }

    public function calculate(
        int $onHand,
        int $reserved = 0,
        int $committed = 0,
        int $damaged = 0,
        int $lost = 0,
        int $safetyStock = 0,
    ): int {
        return max($onHand - $reserved - $committed - $damaged - $lost - $safetyStock, 0);
    }
}
