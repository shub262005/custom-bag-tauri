package com.inventory.inventorymanagement.controller;

import com.inventory.inventorymanagement.dto.AuthResponse;
import com.inventory.inventorymanagement.dto.InitialAdminSetupRequest;
import com.inventory.inventorymanagement.dto.SetupStatusResponse;
import com.inventory.inventorymanagement.service.SetupService;
import jakarta.validation.Valid;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.*;

@RestController
@RequestMapping("/api/v1/setup")
public class SetupController {

    private final SetupService setupService;

    public SetupController(SetupService setupService) {
        this.setupService = setupService;
    }

    @GetMapping("/status")
    public ResponseEntity<SetupStatusResponse> getStatus() {
        return ResponseEntity.ok(setupService.getStatus());
    }

    @PostMapping("/admin")
    public ResponseEntity<AuthResponse> createInitialAdmin(
            @RequestHeader(value = "X-Setup-Token", required = false) String setupToken,
            @Valid @RequestBody InitialAdminSetupRequest request) {
        return new ResponseEntity<>(setupService.createInitialAdmin(setupToken, request), HttpStatus.CREATED);
    }
}
