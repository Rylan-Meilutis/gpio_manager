Device Info
===========

.. automodule:: gpio_manager.DeviceInfo
   :members:
   :undoc-members:

DeviceInfo Class
----------------
`DeviceInfo` identifies the Raspberry Pi the program is running on. Creating it raises `RuntimeError` on
unsupported hardware.

Attributes
----------
- **model** (str): The Raspberry Pi model, e.g. ``"Raspberry Pi 5"``.

- **soc** (str): The system on chip, e.g. ``"BCM2712"``.

**Example**::

    import gpio_manager

    info = gpio_manager.DeviceInfo()
    print(info.model, info.soc)
