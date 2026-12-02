package com.inventory.inventorymanagement.controller;

import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.security.CurrentUserService;
import com.inventory.inventorymanagement.service.PhoneScannerService;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.WebMvcTest;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.context.annotation.Import;
import org.springframework.test.web.servlet.MockMvc;

import static org.springframework.security.test.web.servlet.request.SecurityMockMvcRequestPostProcessors.user;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

@WebMvcTest(PhoneScannerController.class)
@Import(PhoneScannerService.class)
class PhoneScannerDisabledControllerTest {

    @Autowired MockMvc mvc;
    @MockBean CurrentUserService currentUser;
    @MockBean UserRepository userRepository;

    @Test
    void scannerEndpointsAreDisabledByDefault() throws Exception {
        mvc.perform(post("/api/v1/scanner/sessions").with(user("staff").roles("CASHIER")))
                .andExpect(status().isNotFound());
        mvc.perform(get("/api/v1/scanner/device/test-session/status"))
                .andExpect(status().isNotFound());
    }
}
