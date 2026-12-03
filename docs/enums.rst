
Enums
=====

InternPullResistorState
-----------------------
Enum representing the GPIO pin state types for input pins.

- **PULLUP**:
  Pulls the pin up to VCC.

- **PULLDOWN**:
  Pulls the pin down to ground.

- **EXTERNAL**:
  Doesn't use the internal pull resistor.

- **AUTO**:
  Automatically picks the internal pull resistor based on the pin logic level (logic high = pulldown, logic low = pullup) (Default).

PinState
--------
Enum representing the GPIO pin state types for output pins. The state represents the logic state of the pin.

- **HIGH**:
  Pin logic level HIGH.

- **LOW**:
  Pin logic level LOW.

LogicLevel
----------
Enum representing the logic levels of the pins.

- **HIGH**:
  Logic high, when the voltage is close to VCC (Default).

- **LOW**:
  Logic high, when the voltage is close to ground.

TriggerEdge
-----------
Enum representing the trigger edge types for GPIO pins. Triggers are based on logic level changes.

- **RISING**:
  Trigger on the rising edge (from Logic LOW to Logic HIGH).

- **FALLING**:
  Trigger on the falling edge (from Logic HIGH to Logic LOW).

- **BOTH**:
  Trigger on both edges (Default).

SPIMode
-------
Enum representing the SPI clock polarity (CPOL) and clock phase (CPHA).

- **MODE0**:
  CPOL 0, CPHA 0 (Default).

- **MODE1**:
  CPOL 0, CPHA 1.

- **MODE2**:
  CPOL 1, CPHA 0.

- **MODE3**:
  CPOL 1, CPHA 1.

SPIBitOrder
-----------
Enum representing the order bits are shifted out.

- **MSB_FIRST**:
  Most significant bit first (Default).

- **LSB_FIRST**:
  Least significant bit first (not supported by the Raspberry Pi SPI driver).

SPISlaveSelectPolarity
----------------------
Enum representing the active level of the slave select line.

- **ACTIVE_LOW**:
  Active when low (Default).

- **ACTIVE_HIGH**:
  Active when high.

UARTParity
----------
Enum representing the UART parity mode.

- **NONE**:
  No parity bit (Default).

- **EVEN**:
  Even parity.

- **ODD**:
  Odd parity.

- **MARK**:
  Parity bit is always 1.

- **SPACE**:
  Parity bit is always 0.

UARTQueue
---------
Enum selecting which UART queue(s) to flush.

- **INPUT**:
  The input (receive) queue.

- **OUTPUT**:
  The output (transmit) queue.

- **BOTH**:
  Both queues (Default).

UARTParityCheck
---------------
Enum selecting how received bytes with parity errors are handled.

- **NONE**:
  Ignores parity errors (Default).

- **STRIP**:
  Removes bytes with parity errors.

- **REPLACE**:
  Replaces bytes with parity errors with a 0 byte.

- **MARK**:
  Marks bytes with parity errors with a preceding 255 and 0 byte (real 255 bytes are doubled).

PWMPolarity
-----------
Enum representing the polarity of a hardware PWM signal.

- **NORMAL**:
  The signal is high for the duty cycle (Default).

- **INVERSE**:
  The signal is low for the duty cycle.

PinMode
-------
Enum representing the function selected for a GPIO pin.

- **INPUT**, **OUTPUT**:
  Regular GPIO input or output.

- **ALT0** - **ALT8**:
  Alternate functions (e.g. SPI, I2C, UART, PWM). Which function each number selects depends on the pin and Pi model.

- **NULL**:
  No function selected (Raspberry Pi 5 only).
