package com.inventory.inventorymanagement.dto;

public record SetupStatusResponse(
        boolean initialized,
        boolean setupAvailable
) {
}
