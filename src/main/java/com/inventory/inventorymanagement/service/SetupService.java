package com.inventory.inventorymanagement.service;

import com.inventory.inventorymanagement.dto.AuthResponse;
import com.inventory.inventorymanagement.dto.InitialAdminSetupRequest;
import com.inventory.inventorymanagement.dto.SetupStatusResponse;

public interface SetupService {
    SetupStatusResponse getStatus();
    AuthResponse createInitialAdmin(String providedToken, InitialAdminSetupRequest request);
}
