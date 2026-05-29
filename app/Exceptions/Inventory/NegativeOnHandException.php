<?php

namespace App\Exceptions\Inventory;

class NegativeOnHandException extends InventoryDomainException
{
    public function __construct(array $details = [])
    {
        parent::__construct(
            'inventory.negative_on_hand',
            'Movement would make on-hand quantity negative.',
            409,
            $details,
        );
    }
}
