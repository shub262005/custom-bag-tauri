package com.inventory.inventorymanagement.security;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledIfSystemProperty;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.AutoConfigureMockMvc;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.http.MediaType;
import org.springframework.test.context.TestPropertySource;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.transaction.annotation.Transactional;

import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.*;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.*;

/**
 * Opt in with -Dauth.postgres.tests=true. Verifies health, setup-token guard,
 * first-run admin bootstrap, and staff account management on a real PostgreSQL DB.
 */
@SpringBootTest
@AutoConfigureMockMvc
@TestPropertySource(
        locations = "file:src/main/resources/application.properties",
        properties = "app.setup.token=pg-test-setup-token-123"
)
@EnabledIfSystemProperty(named = "auth.postgres.tests", matches = "true")
@Transactional
class DesktopSetupAndUsersPostgresRegressionTest {

    @Autowired MockMvc mockMvc;
    @Autowired ObjectMapper objectMapper;

    @Test
    void healthSetupAndStaffManagementWorkEndToEndOnPostgres() throws Exception {
        mockMvc.perform(get("/api/v1/health"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.status").value("UP"))
                .andExpect(jsonPath("$.database").value("UP"))
                .andExpect(jsonPath("$.lanPhoneScannerEnabled").value(false));

        mockMvc.perform(get("/api/v1/setup/status"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.initialized").value(false))
                .andExpect(jsonPath("$.setupAvailable").value(true));

        // Reject missing/invalid token
        mockMvc.perform(post("/api/v1/setup/admin")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"name\":\"Owner\",\"email\":\"owner@roopam.local\",\"password\":\"OwnerPass!2026\"}"))
                .andExpect(status().isForbidden());

        // Create initial admin with one-time setup token
        String setupJson = mockMvc.perform(post("/api/v1/setup/admin")
                        .header("X-Setup-Token", "pg-test-setup-token-123")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"name\":\"Owner\",\"email\":\"owner@roopam.local\",\"password\":\"OwnerPass!2026\"}"))
                .andExpect(status().isCreated())
                .andExpect(jsonPath("$.user.role").value("ADMIN"))
                .andReturn().getResponse().getContentAsString();
        String adminToken = objectMapper.readTree(setupJson).get("token").asText();

        // Second setup call must fail even with valid token
        mockMvc.perform(post("/api/v1/setup/admin")
                        .header("X-Setup-Token", "pg-test-setup-token-123")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"name\":\"Second\",\"email\":\"second@roopam.local\",\"password\":\"OwnerPass!2026\"}"))
                .andExpect(status().isConflict());

        // Last active admin cannot be deactivated
        long adminId = objectMapper.readTree(setupJson).get("user").get("id").asLong();
        mockMvc.perform(patch("/api/v1/users/{id}/status", adminId)
                        .header("Authorization", "Bearer " + adminToken)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"status\":\"INACTIVE\"}"))
                .andExpect(status().isBadRequest());

        // Create cashier, reset password, deactivate, and verify login blocked when inactive
        String cashierJson = mockMvc.perform(post("/api/v1/users")
                        .header("Authorization", "Bearer " + adminToken)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"name\":\"Cashier\",\"email\":\"cashier@roopam.local\",\"password\":\"CashierPass!1\",\"role\":\"CASHIER\"}"))
                .andExpect(status().isCreated())
                .andReturn().getResponse().getContentAsString();
        JsonNode cashier = objectMapper.readTree(cashierJson);
        long cashierId = cashier.get("id").asLong();

        mockMvc.perform(patch("/api/v1/users/{id}/password", cashierId)
                        .header("Authorization", "Bearer " + adminToken)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"newPassword\":\"CashierPass!2\"}"))
                .andExpect(status().isOk());

        mockMvc.perform(post("/api/v1/auth/login")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"email\":\"cashier@roopam.local\",\"password\":\"CashierPass!2\"}"))
                .andExpect(status().isOk());

        mockMvc.perform(patch("/api/v1/users/{id}/status", cashierId)
                        .header("Authorization", "Bearer " + adminToken)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"status\":\"INACTIVE\"}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.status").value("INACTIVE"));

        mockMvc.perform(post("/api/v1/auth/login")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"email\":\"cashier@roopam.local\",\"password\":\"CashierPass!2\"}"))
                .andExpect(status().isUnauthorized());
    }
}
