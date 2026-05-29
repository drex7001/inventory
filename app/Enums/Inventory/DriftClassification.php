<?php

namespace App\Enums\Inventory;

enum DriftClassification: string
{
    case Matched = 'matched';
    case QuantityDrift = 'quantity_drift';
    case MissingInInventory = 'missing_in_inventory';
    case MissingInLegacy = 'missing_in_legacy';
    case UnmappedReference = 'unmapped_reference';
}
