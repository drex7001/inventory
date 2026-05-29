<?php

namespace App\Enums\Inventory;

enum LocationType: string
{
    case Warehouse = 'warehouse';
    case Store = 'store';
    case Virtual = 'virtual';
}
