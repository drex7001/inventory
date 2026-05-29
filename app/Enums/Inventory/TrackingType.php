<?php

namespace App\Enums\Inventory;

enum TrackingType: string
{
    case Quantity = 'quantity';
    case Serial = 'serial';
    case Batch = 'batch';
}
