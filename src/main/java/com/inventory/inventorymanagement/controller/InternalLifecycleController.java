package com.inventory.inventorymanagement.controller;

import org.springframework.beans.factory.annotation.Value;
import org.springframework.boot.SpringApplication;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestHeader;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.server.ResponseStatusException;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;

@RestController
@RequestMapping("/api/v1/internal")
public class InternalLifecycleController {

    private final ConfigurableApplicationContext context;
    private final String shutdownToken;

    public InternalLifecycleController(
            ConfigurableApplicationContext context,
            @Value("${app.internal.shutdown-token:}") String shutdownToken) {
        this.context = context;
        this.shutdownToken = shutdownToken == null ? "" : shutdownToken.trim();
    }

    @PostMapping("/shutdown")
    public ResponseEntity<Void> shutdown(
            @RequestHeader(value = "X-Internal-Token", required = false) String providedToken) {
        if (shutdownToken.isBlank() || providedToken == null
                || !MessageDigest.isEqual(
                        shutdownToken.getBytes(StandardCharsets.UTF_8),
                        providedToken.trim().getBytes(StandardCharsets.UTF_8))) {
            throw new ResponseStatusException(HttpStatus.FORBIDDEN, "Forbidden");
        }

        Thread shutdownThread = new Thread(() -> {
            try {
                Thread.sleep(75);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            int exitCode = SpringApplication.exit(context, () -> 0);
            System.exit(exitCode);
        }, "roopam-graceful-shutdown");
        shutdownThread.setDaemon(false);
        shutdownThread.start();

        return ResponseEntity.accepted().build();
    }
}
