<?php

namespace App\Exceptions\Inventory;

class ReasonRequiredException extends InventoryDomainException
{
    public function __construct()
    {
        parent::__construct(
            'inventory.reason_required',
            'A reason code is required for this movement.',
            422,
        );
    }
}
