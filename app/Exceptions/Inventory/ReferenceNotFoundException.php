<?php

namespace App\Exceptions\Inventory;

class ReferenceNotFoundException extends InventoryDomainException
{
    public function __construct(string $reference, array $details = [])
    {
        parent::__construct(
            "inventory.{$reference}_not_found",
            ucfirst(str_replace('_', ' ', $reference)).' was not found.',
            404,
            $details,
        );
    }
}
