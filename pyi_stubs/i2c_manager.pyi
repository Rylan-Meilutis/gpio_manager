from typing import Optional, Dict


class I2CManager:
    """I2CManager provides methods to manage I2C communication."""

    def __init__(self) -> None:
        """Initializes a new I2CManager instance."""
        ...

    def open(self, bus: Optional[int] = 1) -> None:
        """
        Opens the I2C bus.

        :param bus: The I2C bus number to open (default is 1).
        """
        ...

    def close(self) -> None:
        """
        Closes the I2C bus.
        """
        ...

    def write_byte(self, addr: int, data: int) -> None:
        """
        Writes a single byte to the I2C slave device.

        :param addr: The I2C slave address.
        :param data: The byte to write.
        """
        ...

    def block_write_byte(self, addr: int, command: int, data: int) -> None:
        """
        Writes a single byte with a command to the I2C slave device.

        :param addr: The I2C slave address.
        :param command: The command to send.
        :param data: The byte to write.
        """
        ...

    def read_byte(self, addr: int) -> int:
        """
        Reads a single byte from the I2C slave device.

        :param addr: The I2C slave address.
        :return: The byte read.
        """
        ...

    def block_read_byte(self, addr: int, command: int) -> int:
        """
        Reads a single byte with a command from the I2C slave device.

        :param addr: The I2C slave address.
        :param command: The command to send before reading.
        :return: The byte read.
        """
        ...

    def write(self, addr: int, data: bytes) -> None:
        """
        Writes data to the I2C slave device.

        :param addr: The I2C slave address.
        :param data: The bytes to write.
        """
        ...

    def block_write(self, addr: int, command: int, data: bytes) -> None:
        """
        Writes data with a command to the I2C slave device.

        :param addr: The I2C slave address.
        :param command: The command to send.
        :param data: The bytes to write.
        """
        ...

    def read(self, addr: int, length: int) -> bytes:
        """
        Reads data from the I2C slave device.

        :param addr: The I2C slave address.
        :param length: The number of bytes to read.
        :return: The bytes read.
        """
        ...

    def block_read(self, addr: int, command: int, length: int) -> bytes:
        """
        Reads data with a command from the I2C slave device.

        :param addr: The I2C slave address.
        :param command: The command to send before reading.
        :param length: The number of bytes to read.
        :return: The bytes read.
        """
        ...

    def write_read(self, addr: int, write_data: bytes, read_length: int) -> bytes:
        """
        Performs a write followed by a read operation.

        :param addr: The I2C slave address.
        :param write_data: The bytes to write.
        :param read_length: The number of bytes to read.
        :return: The bytes read.
        """
        ...

    def block_write_read(self, addr: int, command: int, write_data: bytes, read_length: int) -> bytes:
        """
        Performs a block write followed by a block read operation, both using the same command (register).

        :param addr: The I2C slave address.
        :param command: The command (register) to write to and then read from.
        :param write_data: The bytes to write.
        :param read_length: The number of bytes to read.
        :return: The bytes read.
        """
        ...

    def is_open(self) -> bool:
        """
        Returns True if the I2C bus is open.
        """
        ...

    def get_bus(self) -> int:
        """
        Returns the number of the open I2C bus.
        """
        ...

    def get_clock_speed(self) -> int:
        """
        Returns the bus clock speed in Hz.
        """
        ...

    def set_timeout(self, timeout_ms: int) -> None:
        """
        Sets the maximum duration of a transaction (10 ms resolution).

        :param timeout_ms: The timeout in milliseconds.
        """
        ...

    def set_addr_10bit(self, addr_10bit: bool) -> None:
        """
        Enables or disables 10-bit addressing. Raises RuntimeError if the driver doesn't support it
        (the Raspberry Pi's I2C driver currently doesn't).

        :param addr_10bit: True to enable 10-bit addressing.
        """
        ...

    def get_capabilities(self) -> Dict[str, bool]:
        """
        Returns which I2C/SMBus features the driver supports, with the keys addr_10bit, i2c_block_read,
        i2c_block_write, smbus_quick_command, smbus_receive_byte, smbus_send_byte, smbus_read_byte, smbus_write_byte,
        smbus_read_word, smbus_write_word, smbus_process_call, smbus_block_read, smbus_block_write,
        smbus_block_process_call, smbus_pec and smbus_host_notify.
        """
        ...

    def smbus_quick_command(self, addr: int, command: bool) -> None:
        """
        SMBus Quick Command: sends the R/W bit as the only data.

        :param addr: The I2C slave address.
        :param command: The R/W bit value.
        """
        ...

    def smbus_receive_byte(self, addr: int) -> int:
        """
        SMBus Receive Byte: reads one byte without a command.

        :param addr: The I2C slave address.
        :return: The byte read.
        """
        ...

    def smbus_send_byte(self, addr: int, value: int) -> None:
        """
        SMBus Send Byte: writes one byte without a command.

        :param addr: The I2C slave address.
        :param value: The byte to send.
        """
        ...

    def smbus_read_byte(self, addr: int, command: int) -> int:
        """
        SMBus Read Byte: reads one byte from a register.

        :param addr: The I2C slave address.
        :param command: The register / command code.
        :return: The byte read.
        """
        ...

    def smbus_write_byte(self, addr: int, command: int, value: int) -> None:
        """
        SMBus Write Byte: writes one byte to a register.

        :param addr: The I2C slave address.
        :param command: The register / command code.
        :param value: The byte to write.
        """
        ...

    def smbus_read_word(self, addr: int, command: int, swapped: bool = False) -> int:
        """
        SMBus Read Word: reads a 16-bit little-endian word from a register.

        :param addr: The I2C slave address.
        :param command: The register / command code.
        :param swapped: True for devices that send the word big-endian.
        :return: The word read.
        """
        ...

    def smbus_write_word(self, addr: int, command: int, value: int, swapped: bool = False) -> None:
        """
        SMBus Write Word: writes a 16-bit little-endian word to a register.

        :param addr: The I2C slave address.
        :param command: The register / command code.
        :param value: The word to write.
        :param swapped: True for devices that expect the word big-endian.
        """
        ...

    def smbus_process_call(self, addr: int, command: int, value: int, swapped: bool = False) -> int:
        """
        SMBus Process Call: writes a 16-bit word to a register and reads a 16-bit word back.

        :param addr: The I2C slave address.
        :param command: The register / command code.
        :param value: The word to write.
        :param swapped: True for devices that use big-endian words.
        :return: The word read.
        """
        ...

    def smbus_block_read(self, addr: int, command: int) -> bytes:
        """
        SMBus Block Read: reads up to 32 bytes from a register. The device sends the length.

        :param addr: The I2C slave address.
        :param command: The register / command code.
        :return: The bytes read.
        """
        ...

    def smbus_block_write(self, addr: int, command: int, data: bytes) -> None:
        """
        SMBus Block Write: writes up to 32 bytes to a register, prefixed with the length.

        :param addr: The I2C slave address.
        :param command: The register / command code.
        :param data: The bytes to write.
        """
        ...

    def set_smbus_pec(self, pec: bool) -> None:
        """
        Enables or disables SMBus Packet Error Checking.

        :param pec: True to enable PEC.
        """
        ...
