<?php

namespace App\Services\Inventory;

use App\Models\Inventory\InventoryBalance;

final readonly class BalanceProjection
{
    public function __construct(
        public InventoryBalance $balance,
        public int $resultingOnHand,
    ) {}
}
