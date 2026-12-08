.. gpio-manager documentation master file, created by
   sphinx-quickstart on Thu Oct 24 19:50:11 2024.
   You can adapt this file completely to your liking, but it should at least
   contain the root `toctree` directive.

GPIO Manager Documentation
==========================

Python bindings for the rppal Rust crate that give access to the GPIO, PWM, I2C, SPI and UART peripherals of a
Raspberry Pi.

Installation
------------

.. code-block:: bash

   pip install --upgrade gpio-manager

Requirements
------------

- A Raspberry Pi running Linux (any kernel version, any Raspberry Pi OS release from the last decade, or another distro)
- 64-bit (aarch64) or 32-bit (armv7l) ARM
- CPython 3.9 or newer (tested on 3.9 - 3.15)

Prebuilt wheels are published for both architectures. Each wheel uses the stable Python ABI (abi3), so it works on
every Python version from 3.9 on, including future releases, and no compiler is needed.

.. toctree::
   :maxdepth: 2
   :caption: Contents:

   enums.rst
   gpio_manager.rst
   pwm_manager.rst
   i2c_manager.rst
   spi_manager.rst
   uart_manager.rst
   device_info.rst
   examples.rst


