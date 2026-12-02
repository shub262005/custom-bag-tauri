package com.inventory.inventorymanagement.controller;

import org.springframework.beans.factory.annotation.Value;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import javax.sql.DataSource;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;

@RestController
@RequestMapping("/api/v1/health")
public class HealthController {

    private final DataSource dataSource;
    private final boolean lanPhoneScannerEnabled;

    public HealthController(
            DataSource dataSource,
            @Value("${app.features.lan-phone-scanner-enabled:false}") boolean lanPhoneScannerEnabled) {
        this.dataSource = dataSource;
        this.lanPhoneScannerEnabled = lanPhoneScannerEnabled;
    }

    @GetMapping
    public ResponseEntity<HealthResponse> health() {
        boolean dbUp = isDatabaseUp();
        HealthResponse body = new HealthResponse(
                dbUp ? "UP" : "DOWN",
                dbUp ? "UP" : "DOWN",
                lanPhoneScannerEnabled
        );
        return ResponseEntity.status(dbUp ? HttpStatus.OK : HttpStatus.SERVICE_UNAVAILABLE).body(body);
    }

    private boolean isDatabaseUp() {
        try (Connection connection = dataSource.getConnection();
             PreparedStatement statement = connection.prepareStatement("SELECT 1");
             ResultSet resultSet = statement.executeQuery()) {
            return resultSet.next() && resultSet.getInt(1) == 1;
        } catch (Exception ex) {
            return false;
        }
    }

    public record HealthResponse(String status, String database, boolean lanPhoneScannerEnabled) {
    }
}
